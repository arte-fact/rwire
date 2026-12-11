//! WebSocket server for rwire with stateful client connections.
//!
//! Single port serving both:
//! - HTTP GET / → capsule HTML
//! - WebSocket upgrade → binary DOM protocol with state management

use bytes::Bytes;
use futures::{SinkExt, StreamExt};
use std::any::{Any, TypeId};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::net::{AddrParseError, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::accept_async_with_config;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;

use crate::actions::{ActionKey, Actions, Phase};
use crate::builder::{
    build_synced_update_with_known_symbols, extract_renderers, BuildContext, ClientActionIndices,
    ElementBuilder, SyncedElement,
};
use crate::capsule;
use crate::capsule_gen::{self, CapsuleConfig};
use crate::config::ServerConfig;
use crate::metrics::Metrics;
use crate::protocol::ClientEvent;
use crate::registry::{AdmissionError, ConnectionRegistry};
use crate::session::SessionId;
use crate::state::{ChangeSet, EventContext, HandlerFn, HandlerSpec, State, StorageType};
use crate::theme::ThemeProvider;

// ============================================================================
// Shared Server State
// ============================================================================

/// Message broadcast to connections when shared state changes.
#[derive(Clone, Debug)]
pub enum BroadcastMsg {
    /// State changed, re-render needed.
    StateChanged {
        /// Cache key: "{table}:{session_id}"
        key: String,
        /// TypeId of the state struct
        state_type_id: TypeId,
        /// Which fields changed
        changes: ChangeSet,
    },
    /// The server is shutting down (see [`ServerWithRoot::run_until`]): close
    /// the WebSocket with 1001 "going away" and end the connection.
    Shutdown,
}

/// Cached session state for reconnection.
struct CachedSession {
    states: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
    cached_at: Instant,
}

/// Upper bound on disconnected-session states retained for reconnection. Caps the
/// memory an attacker can pin by churning connections within the eviction TTL.
const MAX_CACHED_SESSIONS: usize = 10_000;

/// Maximum size of an incoming WebSocket message/frame the server will buffer.
/// Client→server traffic is small (binary events, route strings; the protocol
/// decoder caps a parsed payload at 64KB), so a few hundred KB is generous while
/// far below tungstenite's 64 MiB / 16 MiB defaults. Limits reads only.
/// The answer to every client event, after its effects (see [`crate::protocol::opcodes::EVENT_ACK`]).
const EVENT_ACK: [u8; 2] = [
    crate::protocol::opcodes::EVENT_ACK,
    crate::protocol::opcodes::BATCH_END,
];
const MAX_WS_MESSAGE_SIZE: usize = 256 * 1024;
const MAX_WS_FRAME_SIZE: usize = 256 * 1024;

/// Per-connection inbound-event rate limit (token bucket). Capacity is the burst
/// allowance; refill is the sustained rate. 100/s with a 100-event burst is far
/// above human interaction (clicks, typing, even a 60 fps drag) yet caps a
/// well-formed event flood that would otherwise drive unbounded render/broadcast work.
const EVENT_BUCKET_CAPACITY: f64 = 100.0;
const EVENT_REFILL_PER_SEC: f64 = 100.0;

/// Per-connection ceiling on the interned symbol table (distinct strings sent to
/// the client). The table can't be evicted safely (wire indices are positional),
/// so a connection that exceeds this is dropped rather than allowed to grow without
/// bound. Set far above any realistic app vocabulary; a reconnect resets the table.
const MAX_SENT_SYMBOLS: usize = 50_000;

/// Shared state across all connections.
///
/// This holds the single source of truth for persisted state, allowing
/// multiple connections to share state and receive updates when it changes.
pub struct SharedServerState {
    /// Persisted state cache.
    /// Key format: "{table}:{session_id}"
    pub shared_cache: RwLock<HashMap<String, Box<dyn Any + Send + Sync>>>,

    /// Keys that have been modified and need persistence.
    pub dirty_keys: RwLock<HashSet<String>>,

    /// Subscriptions: which connections are watching which keys.
    pub subscriptions: RwLock<HashMap<String, Vec<u64>>>,

    /// Broadcast channels to notify connections of changes.
    pub broadcast_senders: RwLock<HashMap<u64, async_channel::Sender<BroadcastMsg>>>,

    /// Counter for unique connection IDs.
    next_connection_id: AtomicU64,

    /// Persist interval for background task.
    pub persist_interval: Duration,

    /// Capacity of per-connection broadcast channels. Default: 32.
    pub broadcast_capacity: usize,

    /// Cached session states for reconnection.
    session_state_cache: RwLock<HashMap<String, CachedSession>>,

    /// Extension socket tickets issued and not yet used.
    pub(crate) tickets: crate::ext_socket::Tickets,
}

/// Resolve the `shared_cache` key for a state type, or `None` for memory state.
///
/// Persisted state is keyed per session; shared state has one global instance.
/// This is the single source of truth used by every render and mutation path.
fn shared_cache_key(storage: StorageType, table: Option<&str>, session_id: &str) -> Option<String> {
    match storage {
        StorageType::Memory => None,
        StorageType::Persisted => table.map(|t| format!("{t}:{session_id}")),
        StorageType::Shared => table.map(|t| format!("__shared__:{t}")),
    }
}

/// Collect `(TypeId, cache_key)` for every shared/persisted state referenced by
/// these handlers and synced elements — every read of every region, so a region
/// reading two shared states subscribes to both keys. Memory state is omitted
/// (it lives per-connection). Deduplicated; used to drive subscription and
/// state mapping.
fn shared_persisted_keys(
    handlers: &HashMap<u32, HandlerFn>,
    synced: &[SyncedElement],
    session_id: &str,
) -> Vec<(TypeId, String)> {
    let from_handlers = handlers
        .values()
        .map(|h| (h.state_type_id(), h.storage_type(), h.table_name()));
    let from_synced = synced.iter().flat_map(|s| {
        s.reads()
            .iter()
            .map(|read| (read.type_id, read.storage, read.table))
    });

    let mut out: Vec<(TypeId, String)> = Vec::new();
    for (tid, storage, table) in from_handlers.chain(from_synced) {
        if let Some(key) = shared_cache_key(storage, table, session_id) {
            if !out.iter().any(|(t, k)| *t == tid && *k == key) {
                out.push((tid, key));
            }
        }
    }
    out
}

impl SharedServerState {
    /// Create new shared server state with default broadcast capacity (32).
    pub fn new(persist_interval: Duration) -> Arc<Self> {
        Self::with_broadcast_capacity(persist_interval, 32)
    }

    /// Create new shared server state with custom broadcast capacity.
    pub fn with_broadcast_capacity(
        persist_interval: Duration,
        broadcast_capacity: usize,
    ) -> Arc<Self> {
        Arc::new(Self {
            shared_cache: RwLock::new(HashMap::new()),
            dirty_keys: RwLock::new(HashSet::new()),
            subscriptions: RwLock::new(HashMap::new()),
            broadcast_senders: RwLock::new(HashMap::new()),
            next_connection_id: AtomicU64::new(1),
            persist_interval,
            broadcast_capacity,
            session_state_cache: RwLock::new(HashMap::new()),
            tickets: Default::default(),
        })
    }

    /// Mutate a `#[storage(shared)]` state type from outside a connection
    /// (e.g. a background task), then re-render every connection bound to it.
    ///
    /// The instance lives once in `shared_cache`; this locks it, applies `f`,
    /// and broadcasts so all connections diff and push. Handlers mutating shared
    /// state go through the normal handler path instead.
    pub fn update_shared<T: State + Default>(&self, f: impl FnOnce(&mut T)) {
        self.update_shared_changed(ChangeSet::all(), f);
    }

    /// Like [`Self::update_shared`], but broadcasts a specific [`ChangeSet`] so
    /// only renderers whose field dependencies overlap the changed fields
    /// re-render.
    ///
    /// Use this for high-frequency updates that touch a subset of a state's
    /// fields (e.g. a 1 s metrics poll writing only one field) to avoid
    /// re-rendering — and disrupting the inputs of — regions bound to the same
    /// state but reading different fields. Pair with the `FIELD_*` consts the
    /// `State` derive emits, e.g. `ChangeSet::from_fields(&[App::FIELD_HW])`.
    pub fn update_shared_changed<T: State + Default>(
        &self,
        changes: ChangeSet,
        f: impl FnOnce(&mut T),
    ) {
        self.update_shared_if::<T>(|value| {
            f(value);
            Some(changes)
        });
    }

    /// Like [`Self::update_shared_changed`], but `f` decides whether anything
    /// worth broadcasting happened: return `Some(changes)` to notify subscribed
    /// connections, `None` to leave them untouched. Ideal for a periodic ticker
    /// that usually has nothing to do.
    pub fn update_shared_if<T: State + Default>(
        &self,
        f: impl FnOnce(&mut T) -> Option<ChangeSet>,
    ) {
        let key = shared_cache_key(StorageType::Shared, Some(T::TABLE_NAME), "");
        let Some(key) = key else { return };
        let changes = {
            let mut cache = self.shared_cache.write().unwrap_or_else(|e| e.into_inner());
            let slot = cache
                .entry(key.clone())
                .or_insert_with(|| Box::new(T::default()) as Box<dyn Any + Send + Sync>);
            slot.downcast_mut::<T>().and_then(f)
        };
        if let Some(changes) = changes {
            // except_conn_id = 0 is never a real connection id (ids start at 1).
            self.broadcast(&key, TypeId::of::<T>(), changes, 0);
        }
    }

    // ── Async-action registry (see `crate::actions`) ──────────────────────────
    // All mutations go through `update_shared_changed::<Actions>`, so every phase
    // change broadcasts to subscribed connections exactly like any shared state.

    /// Mark an action `Loading` (called by `EventContext::defer`).
    pub fn set_action_loading(&self, key: ActionKey) {
        self.update_shared_changed::<Actions>(ChangeSet::all(), move |a| {
            a.set(key, Phase::Loading);
        });
    }

    /// Resolve an action: `None` removes it (success → idle); `Some(msg)` marks it `Errored`.
    pub fn resolve_action(&self, key: ActionKey, error: Option<String>) {
        self.update_shared_changed::<Actions>(ChangeSet::all(), move |a| match error {
            Some(msg) => a.set(key, Phase::Errored(msg)),
            None => a.clear(&key),
        });
    }

    /// Timeout backstop: fail an action **only if** it is still `Loading`, so a resolution that
    /// already landed isn't clobbered and no wasted broadcast is sent for a settled action.
    pub fn fail_action_if_loading(&self, key: ActionKey, message: &str) {
        if self.action_phase(&key) == Some(Phase::Loading) {
            self.resolve_action(key, Some(message.to_string()));
        }
    }

    /// Drop every action for a session (called when its connection ends).
    pub fn drop_action_session(&self, session: &str) {
        let session = session.to_string();
        self.update_shared_changed::<Actions>(ChangeSet::all(), move |a| a.drop_session(&session));
    }

    /// Read an action's current phase (introspection / backstop / tests).
    pub fn action_phase(&self, key: &ActionKey) -> Option<Phase> {
        let cache = self.shared_cache.read().unwrap_or_else(|e| e.into_inner());
        let cache_key = shared_cache_key(StorageType::Shared, Some(Actions::TABLE_NAME), "")?;
        cache
            .get(&cache_key)
            .and_then(|b| b.downcast_ref::<Actions>())
            .and_then(|a| a.phase(key).cloned())
    }

    /// Allocate unique connection ID.
    pub fn next_connection_id(&self) -> u64 {
        self.next_connection_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Check if state exists in cache.
    pub fn has_state(&self, key: &str) -> bool {
        self.shared_cache
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .contains_key(key)
    }

    /// Insert state into cache (for hydration).
    pub fn insert_state(&self, key: String, state: Box<dyn Any + Send + Sync>) {
        self.shared_cache
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key, state);
    }

    /// Mark a key as dirty (needs persistence).
    pub fn mark_dirty(&self, key: &str) {
        self.dirty_keys
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(key.to_string());
    }

    /// Check if any keys are dirty.
    pub fn has_dirty(&self) -> bool {
        !self
            .dirty_keys
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .is_empty()
    }

    /// Get count of dirty keys.
    pub fn dirty_count(&self) -> usize {
        self.dirty_keys
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .len()
    }

    /// Drain all dirty keys for persistence.
    pub fn drain_dirty(&self) -> Vec<String> {
        let mut dirty = self.dirty_keys.write().unwrap_or_else(|e| e.into_inner());
        dirty.drain().collect()
    }

    /// Register connection's broadcast channel.
    pub fn register_connection(&self, conn_id: u64, sender: async_channel::Sender<BroadcastMsg>) {
        self.broadcast_senders
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(conn_id, sender);
    }

    /// Ask every open connection to close (graceful shutdown). Best effort: a
    /// connection whose channel is full misses it and is aborted after the grace
    /// period instead.
    pub fn close_all_connections(&self) {
        let senders = self
            .broadcast_senders
            .read()
            .unwrap_or_else(|e| e.into_inner());
        for sender in senders.values() {
            let _ = sender.try_send(BroadcastMsg::Shutdown);
        }
    }

    /// Unregister connection on disconnect.
    pub fn unregister_connection(&self, conn_id: u64) {
        self.broadcast_senders
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&conn_id);

        // Remove from all subscriptions
        let mut subs = self
            .subscriptions
            .write()
            .unwrap_or_else(|e| e.into_inner());
        for conn_ids in subs.values_mut() {
            conn_ids.retain(|&id| id != conn_id);
        }
    }

    /// Subscribe connection to state changes for a key.
    pub fn subscribe(&self, conn_id: u64, key: &str) {
        self.subscriptions
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .entry(key.to_string())
            .or_default()
            .push(conn_id);
    }

    /// Hydrate shared cache from a SqliteStore.
    ///
    /// This loads all persisted state from the database into memory.
    /// Should be called at server startup before accepting connections.
    #[cfg(feature = "persist")]
    pub fn hydrate(
        &self,
        store: &crate::persist::SqliteStore,
    ) -> Result<usize, crate::persist::PersistError> {
        // Ensure schemas exist
        store.ensure_schema()?;

        // Load all state into cache
        let states = store.hydrate_all()?;
        let count = states.len();

        let mut cache = self.shared_cache.write().unwrap_or_else(|e| e.into_inner());
        for (key, state) in states {
            cache.insert(key, state);
        }

        Ok(count)
    }

    /// Broadcast state change to subscribed connections.
    pub fn broadcast(
        &self,
        key: &str,
        state_type_id: TypeId,
        changes: ChangeSet,
        except_conn_id: u64,
    ) {
        let msg = BroadcastMsg::StateChanged {
            key: key.to_string(),
            state_type_id,
            changes,
        };

        let subs = self.subscriptions.read().unwrap_or_else(|e| e.into_inner());
        let senders = self
            .broadcast_senders
            .read()
            .unwrap_or_else(|e| e.into_inner());

        if let Some(conn_ids) = subs.get(key) {
            for &conn_id in conn_ids {
                if conn_id != except_conn_id {
                    if let Some(sender) = senders.get(&conn_id) {
                        // Non-blocking send, drop if channel full
                        let _ = sender.try_send(msg.clone());
                    }
                }
            }
        }
    }

    /// Notify every connection that a state type changed, so its renderers
    /// re-evaluate and push a diff.
    ///
    /// Unlike [`Self::broadcast`], this does not require a subscription key. Use
    /// it for process-global state mutated outside a client event (e.g. a
    /// background poller). The `key` of the message is empty; connections render
    /// such updates from their own (memory) state.
    pub fn notify_all(&self, state_type_id: TypeId, changes: ChangeSet) {
        let msg = BroadcastMsg::StateChanged {
            key: String::new(),
            state_type_id,
            changes,
        };
        let senders = self
            .broadcast_senders
            .read()
            .unwrap_or_else(|e| e.into_inner());
        for sender in senders.values() {
            // Non-blocking; drop if a slow connection's channel is full.
            let _ = sender.try_send(msg.clone());
        }
    }

    /// Cache session state on disconnect for later reconnection.
    ///
    /// The cache is bounded to [`MAX_CACHED_SESSIONS`]: if inserting would exceed
    /// it, the oldest entry is evicted first. Without this bound, an attacker
    /// looping connect → disconnect with a fresh cookie each time would accumulate
    /// per-session state for the full 24-hour TTL with no ceiling (memory DoS).
    pub fn cache_session(
        &self,
        session_id: &str,
        states: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
    ) {
        if states.is_empty() {
            return;
        }
        let mut cache = self
            .session_state_cache
            .write()
            .unwrap_or_else(|e| e.into_inner());

        // Evict the oldest entry when at capacity (and this is a new session id,
        // so the insert would grow the map rather than replace in place).
        if cache.len() >= MAX_CACHED_SESSIONS && !cache.contains_key(session_id) {
            if let Some(oldest_key) = cache
                .iter()
                .min_by_key(|(_, c)| c.cached_at)
                .map(|(k, _)| k.clone())
            {
                cache.remove(&oldest_key);
            }
        }

        cache.insert(
            session_id.to_string(),
            CachedSession {
                states,
                cached_at: Instant::now(),
            },
        );
    }

    /// Restore cached session state on reconnect (removes from cache).
    pub fn restore_session(
        &self,
        session_id: &str,
    ) -> Option<HashMap<TypeId, Box<dyn Any + Send + Sync>>> {
        self.session_state_cache
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(session_id)
            .map(|c| c.states)
    }

    /// Evict expired sessions older than the given TTL.
    pub fn evict_expired_sessions(&self, ttl: Duration) {
        self.session_state_cache
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, cached| cached.cached_at.elapsed() < ttl);
    }

    /// Persist all dirty state to the store.
    ///
    /// This is called by the background persist task and during graceful shutdown.
    /// Returns the number of keys successfully persisted.
    #[cfg(feature = "persist")]
    pub fn persist_dirty(
        &self,
        store: &crate::persist::SqliteStore,
    ) -> Result<usize, crate::persist::PersistError> {
        let dirty_keys = self.drain_dirty();
        if dirty_keys.is_empty() {
            return Ok(0);
        }

        let conn = store.connection();
        let conn = conn
            .lock()
            .map_err(|_| crate::persist::PersistError::LockPoisoned)?;

        // Start transaction
        conn.execute("BEGIN TRANSACTION", [])?;

        let mut persisted_count = 0;
        let mut failed_keys = Vec::new();

        for key in &dirty_keys {
            match self.persist_single_state(&conn, store, key) {
                Ok(()) => persisted_count += 1,
                Err(e) => {
                    eprintln!("Failed to persist {}: {}", key, e);
                    failed_keys.push(key.clone());
                }
            }
        }

        if failed_keys.is_empty() {
            conn.execute("COMMIT", [])?;
        } else {
            conn.execute("ROLLBACK", [])?;
            // Re-mark all failed keys as dirty for retry
            for key in failed_keys {
                self.mark_dirty(&key);
            }
        }

        Ok(persisted_count)
    }

    /// Persist a single state to the database.
    #[cfg(feature = "persist")]
    fn persist_single_state(
        &self,
        conn: &rusqlite::Connection,
        store: &crate::persist::SqliteStore,
        key: &str,
    ) -> Result<(), crate::persist::PersistError> {
        // Parse table name and session_id from key
        let mut parts = key.splitn(2, ':');
        let table_name = parts.next().ok_or_else(|| {
            crate::persist::PersistError::ConnectionError("Invalid key format".to_string())
        })?;
        let session_id = parts.next().ok_or_else(|| {
            crate::persist::PersistError::ConnectionError("Invalid key format".to_string())
        })?;

        // Get persistable type info from registry
        let registry = store.registry();
        let registry = registry
            .lock()
            .map_err(|_| crate::persist::PersistError::LockPoisoned)?;
        let persistable = registry
            .get_by_table(table_name)
            .ok_or_else(|| crate::persist::PersistError::TypeNotFound(table_name.to_string()))?;

        // Get state from cache
        let cache = self
            .shared_cache
            .read()
            .map_err(|_| crate::persist::PersistError::LockPoisoned)?;
        let state = cache.get(key).ok_or_else(|| {
            crate::persist::PersistError::ConnectionError(format!("State not in cache: {}", key))
        })?;

        // Save to database using the persistable's save function
        (persistable.save_fn)(conn, session_id, &**state)
    }

    /// Flush all dirty state to the store synchronously.
    ///
    /// This is called during graceful shutdown to ensure all state is persisted
    /// before the server exits. It will retry failed keys up to max_attempts times.
    ///
    /// Returns the total number of keys successfully persisted.
    #[cfg(feature = "persist")]
    pub fn flush_all_dirty(
        &self,
        store: &crate::persist::SqliteStore,
        max_attempts: u32,
    ) -> Result<usize, crate::persist::PersistError> {
        let mut total_persisted = 0;
        let mut attempts = 0;

        while self.has_dirty() && attempts < max_attempts {
            attempts += 1;

            let dirty_count = self.dirty_count();
            eprintln!(
                "Flushing {} dirty keys (attempt {})...",
                dirty_count, attempts
            );

            match self.persist_dirty(store) {
                Ok(count) => {
                    total_persisted += count;
                    eprintln!("  Persisted {} keys successfully.", count);
                }
                Err(e) => {
                    eprintln!("  Flush error: {}", e);
                }
            }
        }

        if self.has_dirty() {
            let remaining = self.dirty_count();
            eprintln!(
                "WARNING: {} keys could not be persisted after {} attempts",
                remaining, max_attempts
            );
        }

        Ok(total_persisted)
    }
}

/// Background task that persists dirty state to the database.
///
/// This task runs in a loop, sleeping for the configured interval between
/// persistence cycles. Dirty keys are drained and persisted in a single
/// transaction for efficiency.
#[cfg(feature = "persist")]
pub async fn persist_task(shared: Arc<SharedServerState>, store: crate::persist::SqliteStore) {
    loop {
        // Wait for persist interval
        tokio::time::sleep(shared.persist_interval).await;

        // Persist dirty state
        match shared.persist_dirty(&store) {
            Ok(count) if count > 0 => {
                // Optionally log: println!("Persisted {} keys", count);
            }
            Ok(_) => {
                // No dirty keys
            }
            Err(e) => {
                eprintln!("Persist task error: {}", e);
            }
        }
    }
}

/// Background task that evicts expired session state caches.
///
/// Runs periodically at half the TTL interval. Sessions older than the TTL
/// are removed to prevent unbounded memory growth.
pub async fn session_eviction_task(shared: Arc<SharedServerState>, ttl: Duration) {
    loop {
        tokio::time::sleep(ttl / 2).await;
        shared.evict_expired_sessions(ttl);
    }
}

/// Backstop for a deferred action: after [`crate::actions::LOADING_TIMEOUT`], fail it if it is
/// still `Loading`, so a worker that crashed or forgot to resolve can't leave a control spinning
/// forever. Armed when a deferring handler returns without having resolved its action; it exits
/// as soon as it fires.
pub(crate) fn spawn_action_timeout(shared: Arc<SharedServerState>, key: ActionKey) {
    tokio::spawn(async move {
        tokio::time::sleep(crate::actions::LOADING_TIMEOUT).await;
        shared.fail_action_if_loading(key, "timed out");
    });
}

// ============================================================================
// Server Builder
// ============================================================================

/// Server builder - first step.
pub struct ServerBuilder {
    addr: SocketAddr,
    persist_interval: Duration,
    base_path: Option<String>,
}

/// Server with root element configured, ready to run.
pub struct ServerWithRoot<F> {
    addr: SocketAddr,
    persist_interval: Duration,
    root: F,
    shared: Option<Arc<SharedServerState>>,
    capsule_config: Option<CapsuleConfig>,
    base_path: Option<String>,
    route_handler: Option<HandlerFn>,
    router: Option<crate::router::Router>,
    theme_provider: Option<ThemeProvider>,
    auth: Option<AuthGate>,
    delegated: Option<Arc<crate::delegated_auth::DelegatedAuth>>,
    config: ServerConfig,
    assets: Vec<Asset>,
    asset_dirs: Vec<crate::asset_dir::AssetDir>,
    ext_sockets: Vec<crate::ext_socket::ExtSocketRoute>,
}

/// The application's files: fixed ones ([`ServerWithRoot::asset`]) and
/// folders read from disk ([`ServerWithRoot::asset_dir`]).
struct ServedFiles {
    assets: Vec<Asset>,
    dirs: Vec<crate::asset_dir::AssetDir>,
    /// The extension sockets ([`ServerWithRoot::ext_socket`]).
    sockets: Vec<crate::ext_socket::ExtSocketRoute>,
}

/// A file the server serves as it is, at a path of the application's choosing:
/// a runtime extension of its own (`/_rw/ext/<name>.js`, what
/// [`ElementBuilder::ext`] loads), an image, a font. Served before auth, like
/// the PWA assets, so a browser can fetch it without a session.
struct Asset {
    path: String,
    content_type: Cow<'static, str>,
    body: Cow<'static, [u8]>,
    /// The `Cache-Control` directive it is served with.
    cache: &'static str,
    /// `body` gzipped, for a text file where it pays (set at startup).
    gzip: Option<Vec<u8>>,
}

/// How long a browser keeps an asset served as it is: an hour.
const ASSET_CACHE: &str = "public, max-age=3600";
/// How long a browser keeps an asset whose path names its content: a year,
/// never revalidated.
const ASSET_CACHE_FOREVER: &str = "public, max-age=31536000, immutable";

impl Server {
    /// Start building a server bound to the given address.
    pub fn bind(addr: &str) -> Result<ServerBuilder, AddrParseError> {
        Ok(ServerBuilder {
            addr: addr.parse()?,
            persist_interval: Duration::from_millis(100),
            base_path: None,
        })
    }
}

/// Marker type for the Server namespace.
pub struct Server;

/// Startup error when `.routes(..)` is set but the page tree has no `outlet()`.
pub const ROUTER_WITHOUT_OUTLET: &str = "rwire: a Router is registered with `.routes(..)` \
     but the page tree passed to `.root(..)` has no `outlet()` (looked through every synced \
     region rendered with its default state), so navigation would have nothing to re-render \
     and the page would freeze. Put `rwire::outlet()` in the persistent shell where the \
     matched view should render, or drop `.routes(..)` and route with `on_route` instead \
     (one routing model per page tree: see .claude/skills/rwire/SKILL.md, section 4, \
     \"Reactivity + routing rules\").";

impl ServerBuilder {
    /// Configure persist interval (default 100ms).
    pub fn persist_interval(mut self, interval: Duration) -> Self {
        self.persist_interval = interval;
        self
    }

    /// Mount the whole app under a URL prefix (e.g. `/preview/<id>`), set right alongside the bind
    /// address so a deployment reads both from its environment in one place. Applied to the capsule
    /// last (at [`run`](ServerWithRoot::run)), so it survives a later `.capsule_config(...)`; an
    /// empty prefix is a no-op. See [`CapsuleConfig::base_path`](crate::CapsuleConfig::base_path).
    pub fn base_path(mut self, prefix: impl Into<String>) -> Self {
        self.base_path = Some(prefix.into());
        self
    }

    /// Set the root element builder function.
    ///
    /// This function is called once per connection to build the initial DOM.
    /// The returned ElementBuilder can contain synced elements that will
    /// automatically re-render when state changes.
    pub fn root<F>(self, f: F) -> ServerWithRoot<F>
    where
        F: Fn() -> ElementBuilder + Send + Sync + 'static,
    {
        ServerWithRoot {
            addr: self.addr,
            persist_interval: self.persist_interval,
            root: f,
            shared: None,
            capsule_config: None,
            base_path: self.base_path,
            route_handler: None,
            router: None,
            theme_provider: None,
            auth: None,
            delegated: None,
            config: ServerConfig::default(),
            assets: Vec::new(),
            asset_dirs: Vec::new(),
            ext_sockets: Vec::new(),
        }
    }
}

/// Fold a builder-level `base_path` into the capsule config as the final step before capsule
/// generation. Applied last so it wins regardless of where `.base_path(...)` sat relative to
/// `.capsule_config(...)`; an empty/`"/"`-only prefix is dropped (a true no-op that leaves the
/// basic capsule intact), and a base with no prior config forces a default styled capsule so the
/// `const BASE` line is still emitted.
fn apply_base_path(
    config: Option<CapsuleConfig>,
    base_path: Option<String>,
) -> Option<CapsuleConfig> {
    let base_path = base_path.filter(|prefix| !prefix.trim().trim_end_matches('/').is_empty());
    match (config, base_path) {
        (Some(config), Some(base)) => Some(config.base_path(base)),
        (None, Some(base)) => Some(CapsuleConfig::default().base_path(base)),
        (config, None) => config,
    }
}

impl<F> ServerWithRoot<F>
where
    F: Fn() -> ElementBuilder + Send + Sync + Clone + 'static,
{
    /// Serve `body` as it is at `path` (`"/_rw/ext/map.js"`, `"/logo.png"`),
    /// with the given content type. This is how an application, or a crate
    /// beside the framework, ships a runtime extension of its own: the loader
    /// asks for `/_rw/ext/<name>.js` the first time a batch hints `<name>`.
    pub fn asset(
        mut self,
        path: impl Into<String>,
        content_type: &'static str,
        body: impl Into<Cow<'static, [u8]>>,
    ) -> Self {
        self.assets.push(Asset {
            path: path.into(),
            content_type: Cow::Borrowed(content_type),
            body: body.into(),
            cache: ASSET_CACHE,
            gzip: None,
        });
        self
    }

    /// Accept WebSocket handshakes on `path` (`"/_rw/ext/<name>/ws"`) for a
    /// runtime extension's own stream, and hand each accepted socket to
    /// `handler`. The handshake passes the page socket's gates (auth, Origin,
    /// admission caps) and must carry a single-use ticket (`?t=`) issued by
    /// a render of the same session: see [`crate::ext_socket`].
    pub fn ext_socket<H, Fut>(mut self, path: impl Into<String>, handler: H) -> Self
    where
        H: Fn(crate::ext_socket::ExtSocket) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        self.ext_sockets.push(crate::ext_socket::ExtSocketRoute {
            path: path.into(),
            handler: Arc::new(move |socket| Box::pin(handler(socket))),
        });
        self
    }

    /// Serve a file as it is, kept by the browser for a year: for a path that
    /// carries a hash of its content (`/_app/shapes-3fa9c1.svg`), so a new
    /// content is a new path and the old one may live on in the cache.
    pub fn asset_forever(
        mut self,
        path: impl Into<String>,
        content_type: &'static str,
        body: impl Into<Cow<'static, [u8]>>,
    ) -> Self {
        self.assets.push(Asset {
            path: path.into(),
            content_type: Cow::Borrowed(content_type),
            body: body.into(),
            cache: ASSET_CACHE_FOREVER,
            gzip: None,
        });
        self
    }

    /// Serve the files of the folder `dir` under the URL prefix `prefix`
    /// (`"/media"`): `GET /media/2026/cover.png` reads `dir/2026/cover.png`
    /// from disk on each request, so files added while the server runs are
    /// served too.
    ///
    /// **Behind the auth gate.** With [`Self::auth`] or [`Self::auth_with`], a
    /// request needs the same session as the page; without a gate the folder
    /// is open. Use [`Self::public_asset_dir`] for a folder anyone may read.
    ///
    /// Only regular files inside `dir` are served: `..`, encoded or not,
    /// hidden files (`.name`), symbolic links leading out of `dir` and
    /// directory listings are refused with a `404`. The `Content-Type` comes
    /// from an allowlist of media extensions (images, video, audio, fonts,
    /// PDF, text), anything else is `application/octet-stream`, and responses
    /// carry `nosniff` and a sandboxing CSP. Responses support `ETag` /
    /// `Last-Modified` revalidation (`304`), `Cache-Control: no-cache`, a
    /// single `Range` (video seeking) and `HEAD`, and stream the file.
    ///
    /// # Panics
    ///
    /// If `prefix` is empty or `/`: a folder can't take the whole site.
    pub fn asset_dir(mut self, prefix: &str, dir: impl Into<std::path::PathBuf>) -> Self {
        self.asset_dirs
            .push(crate::asset_dir::AssetDir::new(prefix, dir, false));
        self
    }

    /// [`Self::asset_dir`] served before the auth gate, to every visitor: for
    /// public media of a gated app (a logo on the login page, shared images).
    pub fn public_asset_dir(mut self, prefix: &str, dir: impl Into<std::path::PathBuf>) -> Self {
        self.asset_dirs
            .push(crate::asset_dir::AssetDir::new(prefix, dir, true));
        self
    }

    /// Gate all access — the page *and* the WebSocket — behind a login form.
    ///
    /// Unauthenticated page requests get the login page; a successful `POST
    /// /login` issues a random session cookie that subsequent requests (and the
    /// WebSocket upgrade) must present. `GET /logout` clears it. Off by default;
    /// wire it from env in the application so local development stays open.
    ///
    /// Exclusive with [`Self::auth_with`]: configuring both makes `run()` fail
    /// with [`AUTH_CONFLICT`].
    pub fn auth(mut self, user: impl Into<String>, password: impl Into<String>) -> Self {
        self.auth = Some(AuthGate::new(user.into(), password.into()));
        self
    }

    /// Delegate authentication to an external authority (an identity hub, an SSO
    /// gateway): every page request and WebSocket handshake carrying the session
    /// cookie is judged by the validator, successes are cached briefly, and open
    /// WebSockets are re-validated. Handlers read the result with
    /// [`EventContext::identity`](crate::EventContext::identity). See
    /// [`DelegatedAuth`](crate::DelegatedAuth) for the options and
    /// [`crate::delegated_auth`] for the behaviour.
    ///
    /// Exclusive with [`Self::auth`]: configuring both makes `run()` fail with
    /// [`AUTH_CONFLICT`] rather than silently keep one of them.
    pub fn auth_with(mut self, auth: crate::delegated_auth::DelegatedAuth) -> Self {
        self.delegated = Some(Arc::new(auth));
        self
    }

    /// Brand/title shown on the login form (with a glyph). Call after [`auth`];
    /// no-op if auth isn't enabled.
    pub fn auth_brand(mut self, brand: impl Into<String>) -> Self {
        if let Some(gate) = self.auth.as_mut() {
            gate.brand = Some(brand.into());
        }
        self
    }

    /// Set a stable **development** session token. When set, login issues this token as the
    /// session cookie and the gate accepts it without consulting the in-memory token map — so it
    /// stays valid across server restarts. A rebuild (e.g. `cargo watch`) then keeps an open tab
    /// logged in (and on its current route, since the client reloads in place) instead of bouncing
    /// it to the login form.
    ///
    /// Intended for local development only — drive it from an env var and leave it unset in
    /// production, where sessions should stay ephemeral. Call after [`auth`]; no-op without it.
    pub fn dev_session(mut self, token: impl Into<String>) -> Self {
        if let Some(gate) = self.auth.as_mut() {
            gate.dev_token = Some(token.into());
        }
        self
    }

    /// Set a pre-created shared server state.
    ///
    /// Use this when you need to hydrate state from a database before running
    /// the server. This allows persistence to be configured before accepting
    /// connections.
    pub fn with_shared_state(mut self, shared: Arc<SharedServerState>) -> Self {
        self.shared = Some(shared);
        self
    }

    /// Set the capsule configuration for styled output.
    ///
    /// This enables the styling system with theme support and component CSS.
    /// The capsule carries the global CSS; utility rules stream over the wire
    /// (`STYLE_DEF`) the first time a connection uses them.
    pub fn capsule_config(mut self, config: CapsuleConfig) -> Self {
        self.capsule_config = Some(config);
        self
    }

    /// Mount the whole app under a URL prefix (e.g. `/preview/<id>`) — see
    /// [`CapsuleConfig::base_path`](crate::CapsuleConfig::base_path). Reachable behind a same-origin
    /// reverse proxy (which strips the prefix) with no server-side path changes. Applied to the
    /// capsule **last** at [`run`](Self::run), so chain order doesn't matter — setting it before or
    /// after `.capsule_config(...)` both work, and it can't be silently clobbered. Empty = no-op.
    pub fn base_path(mut self, prefix: impl Into<String>) -> Self {
        self.base_path = Some(prefix.into());
        self
    }

    /// Configure connection limits and timeouts (admission control).
    ///
    /// Sets the total/per-IP connection caps enforced before each WebSocket
    /// upgrade, and the limits surfaced by the `/health` and `/ready` endpoints.
    /// Defaults to [`ServerConfig::default`] (10k total, 100 per IP).
    pub fn config(mut self, config: ServerConfig) -> Self {
        self.config = config;
        self
    }

    /// Register a handler for client-side route changes.
    ///
    /// When the browser URL changes (via link click or back/forward button),
    /// the client sends a route message to the server. This handler receives
    /// the new path via `ctx.text()` and can update state accordingly.
    ///
    /// # Example
    ///
    /// ```ignore
    /// #[handler]
    /// fn on_route(state: &mut AppState, ctx: &EventContext) {
    ///     if let Some(path) = ctx.text() {
    ///         state.current_path = path.to_string();
    ///     }
    /// }
    ///
    /// Server::bind("0.0.0.0:9000")?
    ///     .root(root)
    ///     .on_route(on_route_spec())
    ///     .run()
    ///     .await
    /// ```
    pub fn on_route(mut self, handler: HandlerSpec) -> Self {
        self.route_handler = handler.remote_handler;
        self
    }

    /// Set the theme for this server.
    ///
    /// Accepts a `ThemeProvider` created by the `#[theme]` attribute macro.
    /// The theme is used for:
    /// 1. Default CSS variables in the capsule `<head>` (FOUC prevention)
    /// 2. A built-in synced renderer that outputs a `<style>` element
    /// 3. Per-connection `Theme` state that handlers can mutate via `&mut Theme`
    ///
    /// # Example
    ///
    /// ```ignore
    /// #[theme]
    /// fn app_theme() -> Theme {
    ///     Theme::dark().accent("#5E81AC")
    /// }
    ///
    /// Server::bind("0.0.0.0:9000")?
    ///     .root(app)
    ///     .theme(app_theme)
    ///     .run().await
    /// ```
    pub fn theme(mut self, provider: ThemeProvider) -> Self {
        self.theme_provider = Some(provider);
        self
    }

    /// Register a router that drives the [`outlet`](crate::router::outlet) runtime.
    ///
    /// On every navigation, the framework updates the built-in `CurrentRoute` state and the
    /// `outlet()` in your shell renders the matched view. Place an `outlet()` in the tree passed
    /// to [`root`](Self::root) — directly or inside a renderer's output. Without one,
    /// [`run`](Self::run) refuses to start ([`ROUTER_WITHOUT_OUTLET`]): navigation would have
    /// nothing to re-render. This is an alternative to the `on_route` + root-rerender model; use one or
    /// the other, not both. (Capsule contents are not affected: names and CSS stream lazily over
    /// the wire regardless of routes.)
    pub fn routes(mut self, router: crate::router::Router) -> Self {
        self.router = Some(router);
        self
    }

    /// Get the shared server state, creating it if needed.
    ///
    /// Call this before `run()` to get a reference to the shared state for
    /// hydration and persistence setup. The same instance will be used when
    /// `run()` is called.
    pub fn shared_state(&mut self) -> Arc<SharedServerState> {
        self.shared
            .get_or_insert_with(|| SharedServerState::new(self.persist_interval))
            .clone()
    }

    /// Run the server, accepting connections until the process ends.
    ///
    /// Must be awaited inside a tokio runtime (`#[tokio::main]`, or
    /// `tokio::spawn(server.run())` from an application that already has one).
    /// For a clean stop, use [`Self::run_until`].
    pub async fn run(self) -> Result<(), Box<dyn Error>> {
        self.run_until(std::future::pending()).await
    }

    /// Run the server until `shutdown` resolves, then stop gracefully: stop
    /// accepting, close every WebSocket with 1001 "going away" (the client
    /// reconnects once a server is back), wait up to [`SHUTDOWN_GRACE`] for
    /// connections to end, abort the rest, and return `Ok(())`.
    ///
    /// ```ignore
    /// let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    /// let server = tokio::spawn(server.run_until(async { let _ = stopped.await; }));
    /// // … later, e.g. on Ctrl-C:
    /// let _ = stop.send(());
    /// ```
    ///
    /// State persisted by the application's own `persist_task` is not flushed
    /// here: call `SharedServerState::flush_all_dirty` after it returns.
    pub async fn run_until(
        self,
        shutdown: impl std::future::Future<Output = ()> + Send,
    ) -> Result<(), Box<dyn Error>> {
        if self.auth.is_some() && self.delegated.is_some() {
            return Err(AUTH_CONFLICT.into());
        }
        let listener = bind_reusable(self.addr)?;

        // Use provided shared state or create new
        let shared = self
            .shared
            .unwrap_or_else(|| SharedServerState::new(self.persist_interval));

        // Pre-analyze the root element to determine used types for tree shaking
        let root_element = (self.root)();

        // Install the app's router (if any) so each connection's `outlet()` renders the
        // matched view, and the startup analysis below walks the "/" view. A router
        // with no `outlet()` to drive would leave every navigation frozen: refuse to start.
        if let Some(router) = self.router {
            if !crate::router::has_outlet(&root_element) {
                return Err(ROUTER_WITHOUT_OUTLET.into());
            }
            crate::router::install_router(std::sync::Arc::new(router));
        }
        let mut ctx = BuildContext::new();

        // Extract renderers and create default states for proper tree walking.
        // A region reading several states gets a default for each of its reads.
        let renderers = extract_renderers(&root_element);
        let mut default_states: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
        for renderer in &renderers {
            for read in renderer.reads() {
                if let Some(default) = renderer.default_state_for(read.type_id) {
                    default_states.entry(read.type_id).or_insert(default);
                }
            }
        }

        // Analyze the root (symbols and composite style patterns). Scoped so the (non-Send) cache
        // read guard is dropped before any `.await`, keeping `run()`'s future
        // Send (it may be spawned).
        {
            let shared_cache_guard = shared
                .shared_cache
                .read()
                .unwrap_or_else(|e| e.into_inner());
            let mut states_map: HashMap<TypeId, &(dyn Any + Send + Sync)> = default_states
                .iter()
                .map(|(k, v)| (*k, v.as_ref()))
                .collect();
            // Shared state may have been primed before run(); analyze the real
            // instance so its conditional branches (and their tokens) are walked
            // into the capsule rather than the empty default. Every read of every
            // renderer contributes its cache key.
            for r in &renderers {
                for read in r.reads() {
                    if let Some(key) = shared_cache_key(read.storage, read.table, "") {
                        if let Some(state) = shared_cache_guard.get(&key) {
                            states_map.insert(read.type_id, state.as_ref());
                        }
                    }
                }
            }

            if states_map.is_empty() {
                // No renderers - use simple collect_symbols with placeholder
                let placeholder: () = ();
                ctx.collect_symbols(&root_element, &placeholder);
                ctx.analyze_style_patterns(&root_element);
                ctx.emit(&root_element, &placeholder);
            } else {
                // Use multi-state collection for proper renderer handling
                ctx.collect_symbols_multi(&root_element, &states_map);
                ctx.analyze_style_patterns(&root_element);
                ctx.emit_multi(&root_element);
            }
        }

        // Resolve initial theme if provider is set
        let initial_theme = self.theme_provider.as_ref().map(|p| p.init());

        // Fold a builder-level base_path into the capsule config as the final step, so it wins
        // regardless of chain order and works with or without a prior `.capsule_config(...)`.
        let capsule_config = apply_base_path(self.capsule_config, self.base_path);
        let mut files = self.assets;
        // The capsule's favicon is served like an `asset()` (an explicit
        // `.asset("/favicon.ico", ..)` registered earlier wins).
        if let Some(icon) = capsule_config.as_ref().and_then(|c| c.favicon.clone()) {
            files.push(Asset {
                path: "/favicon.ico".to_string(),
                content_type: Cow::Owned(icon.content_type),
                body: icon.bytes,
                cache: ASSET_CACHE,
                gzip: None,
            });
        }
        // Text files are gzipped once, here.
        for file in &mut files {
            file.gzip = crate::compress::gzip_if_worth_it(&file.content_type, &file.body);
        }
        let assets = Arc::new(ServedFiles {
            assets: files,
            dirs: self.asset_dirs,
            sockets: self.ext_sockets,
        });

        let gated = self.auth.is_some() || self.delegated.is_some();
        // Generate capsule - styled if config provided, basic otherwise.
        // Also freeze PWA assets (manifest/sw/icons) keyed to the capsule's hash.
        let (capsule, mode_capsules, pwa_assets, ssr_exclude) = if let Some(config) = capsule_config
        {
            // If theme provider is set, override config theme with initial theme
            let config = if let Some(ref theme) = initial_theme {
                config.theme(theme.clone())
            } else {
                config
            };

            // The capsule's static CSS only needs composite classes + globals;
            // utility/pseudo/breakpoint rules (.u/.h/.b) are delivered lazily over
            // the wire (STYLE_DEF), and the small u8 enum maps are shipped whole.
            // So only the composite table feeds the config (client actions ride inside the bundle).
            let composite_css = ctx.composite_table().generate_css();
            let mut config = config.with_composite_css(composite_css);

            // Static first paint (SSR): rendered per request (see `Page::Ssr`), for
            // the requested route and the current shared state. Leave a slot for
            // the markup and one for the utility CSS its classes reference (they'd
            // otherwise arrive lazily, after first paint).
            // The paint has no visitor identity: behind an auth gate it is off
            // unless the app allows it (`ssr_behind_auth`).
            if config.ssr && gated && !config.ssr_behind_auth {
                config.ssr = false;
                println!(
                    "SSR: off behind auth (the paint has no visitor identity); \
                     allow it with CapsuleConfig::ssr_behind_auth(true)"
                );
            }
            if config.ssr {
                config.ssr_html = SSR_HTML_SLOT.to_string();
            }

            // Generate CSS and embed in capsule HTML <style> tag.
            let mut css = capsule_gen::generate_capsule_css(&config);
            if config.ssr {
                css.push_str(SSR_CSS_SLOT);
            }
            let capsule = capsule_gen::generate_styled_capsule(&config, &css);
            // A mode the visitor picked (the `rw_mode` cookie, see `ThemeMode`) gets
            // its own page, so the first paint is already in that mode.
            let mode_capsules: Vec<(crate::theme::ThemeMode, String)> = if initial_theme.is_some() {
                use crate::theme::ThemeMode;
                [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System]
                    .into_iter()
                    .filter(|m| *m != config.theme.mode)
                    .map(|mode| {
                        let mut alt = config.clone();
                        alt.theme.mode = mode;
                        let mut css = capsule_gen::generate_capsule_css(&alt);
                        if alt.ssr {
                            css.push_str(SSR_CSS_SLOT);
                        }
                        (mode, capsule_gen::generate_styled_capsule(&alt, &css))
                    })
                    .collect()
            } else {
                Vec::new()
            };

            // PWA: version the service-worker cache by the capsule's hash so a new
            // build invalidates the old shell. The head tags are already inlined.
            let pwa_assets = config.pwa.as_ref().map(|p| {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                capsule.hash(&mut h);
                Arc::new(p.freeze_served(&config.theme, h.finish()))
            });
            (capsule, mode_capsules, pwa_assets, config.ssr_exclude)
        } else {
            (
                capsule_gen::generate_capsule(),
                Vec::new(),
                None,
                Vec::new(),
            )
        };

        let capsule_size = capsule.len();
        let capsule = Arc::new(Pages {
            default: Page::new(capsule, &ssr_exclude),
            modes: mode_capsules
                .into_iter()
                .map(|(mode, page)| (mode, Page::new(page, &ssr_exclude)))
                .collect(),
        });
        let composite_table = Arc::new(ctx.composite_table().clone());

        println!("Server listening on http://{}", self.addr);
        println!("Capsule: {capsule_size} bytes");

        let root = Arc::new(self.root);
        let route_handler = self.route_handler.map(Arc::new);
        let initial_theme = initial_theme.map(Arc::new);
        let auth = Arc::new(self.auth);
        if auth.is_some() {
            println!("Auth: HTTP Basic enabled");
        }
        let delegated = self.delegated;
        if delegated.is_some() {
            println!("Auth: delegated");
        }

        // Admission control: a shared registry tracks live connections so the
        // accept loop can reject over-limit clients (total + per-IP) before doing
        // any per-connection work, and the /health and /ready endpoints can report.
        let registry = Arc::new(ConnectionRegistry::new());
        let config = Arc::new(self.config);
        // Prometheus metrics, exported at GET /metrics.
        let metrics = Arc::new(Metrics::new());
        println!(
            "Limits: {} total, {} per IP",
            config.max_connections, config.max_connections_per_ip
        );

        // Spawn session eviction task (24-hour TTL)
        let eviction = {
            let shared = Arc::clone(&shared);
            // Disconnected sessions keep their state for a day, so a phone that
            // switches apps (or a PWA relaunch) comes back to the same seat.
            tokio::spawn(session_eviction_task(shared, Duration::from_secs(86_400)))
        };

        // Every connection task is tracked, so a shutdown can wait for them.
        let mut connections = tokio::task::JoinSet::new();
        let mut shutdown = std::pin::pin!(shutdown);
        loop {
            let accepted = {
                use futures::future::{select, Either};
                let accept = std::pin::pin!(listener.accept());
                match select(accept, shutdown.as_mut()).await {
                    Either::Left((Ok(accepted), _)) => Some(accepted),
                    // The listener failed (as before: stop serving) or shutdown fired.
                    Either::Left((Err(_), _)) | Either::Right(_) => None,
                }
            };
            let Some((stream, peer_addr)) = accepted else {
                break;
            };
            // An event's answer is two small frames (the DOM update, then EVENT_ACK).
            // With Nagle on, the second waits for the client's ACK of the first,
            // which delayed-ACK holds back ~40 ms: every click would pay it.
            let _ = stream.set_nodelay(true);
            // Reap finished connections so the set only holds live ones.
            while connections.try_join_next().is_some() {}
            let root = Arc::clone(&root);
            let capsule = Arc::clone(&capsule);
            let shared = Arc::clone(&shared);
            let route_handler = route_handler.clone();
            let initial_theme = initial_theme.clone();
            let composite_table = Arc::clone(&composite_table);
            let auth = Arc::clone(&auth);
            let delegated = delegated.clone();
            let registry = Arc::clone(&registry);
            let config = Arc::clone(&config);
            let metrics = Arc::clone(&metrics);
            let pwa_assets = pwa_assets.clone();
            let assets = Arc::clone(&assets);
            connections.spawn(async move {
                handle_client(
                    stream,
                    peer_addr,
                    root,
                    capsule,
                    shared,
                    route_handler,
                    initial_theme,
                    composite_table,
                    auth,
                    delegated,
                    registry,
                    config,
                    metrics,
                    pwa_assets,
                    assets,
                )
                .await;
            });
        }

        // Graceful stop: no new connections, ask open sockets to close, give them
        // a bounded time, then abort whatever is left (dropping the set aborts).
        drop(listener);
        eviction.abort();
        shared.close_all_connections();
        let drained = timeout(SHUTDOWN_GRACE, async {
            while connections.join_next().await.is_some() {}
        })
        .await;
        if drained.is_err() {
            println!(
                "Shutdown: {} connection(s) still open after {:?}, aborting",
                connections.len(),
                SHUTDOWN_GRACE
            );
        }
        println!("Server stopped");
        Ok(())
    }
}

/// Where the per-request static first paint goes in an `ssr(true)` capsule.
const SSR_HTML_SLOT: &str = "\u{1}rwire-ssr-html\u{1}";
/// Where the CSS of that paint goes, inside the capsule's `<style>`.
const SSR_CSS_SLOT: &str = "\u{1}rwire-ssr-css\u{1}";

/// The page served for a `GET`: the capsule as generated at startup, or, with
/// `ssr(true)`, the capsule around a static first paint rendered per request.
enum Page {
    /// The capsule, and the same gzipped once at startup (`None` if the
    /// encoder failed: the capsule is then always sent as it is).
    Fixed { html: String, gzip: Option<Vec<u8>> },
    /// The capsule split at [`SSR_CSS_SLOT`] and [`SSR_HTML_SLOT`].
    Ssr {
        head: String,
        mid: String,
        tail: String,
        /// Routes served without the paint ([`CapsuleConfig::ssr_exclude`]).
        exclude: Vec<crate::router::RoutePattern>,
    },
}

/// The capsule page, plus one per other theme mode when the app has a theme
/// (picked by the visitor's `rw_mode` cookie, see [`theme_in_visitor_mode`]).
struct Pages {
    default: Page,
    modes: Vec<(crate::theme::ThemeMode, Page)>,
}

impl Pages {
    /// The page whose theme CSS is in `theme`'s mode.
    fn for_mode(&self, theme: Option<&crate::theme::Theme>) -> &Page {
        theme
            .and_then(|t| self.modes.iter().find(|(m, _)| *m == t.mode))
            .map_or(&self.default, |(_, page)| page)
    }
}

impl Page {
    fn fixed(html: String) -> Self {
        let gzip = crate::compress::gzip(html.as_bytes());
        Page::Fixed { html, gzip }
    }

    fn new(capsule: String, exclude: &[String]) -> Self {
        let Some((head, rest)) = capsule.split_once(SSR_CSS_SLOT) else {
            return Page::fixed(capsule);
        };
        let Some((mid, tail)) = rest.split_once(SSR_HTML_SLOT) else {
            return Page::fixed(capsule);
        };
        Page::Ssr {
            head: head.to_string(),
            mid: mid.to_string(),
            tail: tail.to_string(),
            exclude: exclude
                .iter()
                .map(|p| crate::router::RoutePattern::new(p))
                .collect(),
        }
    }

    /// The status line and page for a `GET` of `target` (the request-line
    /// target), and whether the page is gzipped, or `None` for a short `404`
    /// (see [`page_status`]). The page is gzipped when `gzip` (the client
    /// takes it): once at startup for the fixed capsule, here for the
    /// per-request `ssr(true)` page; if the encoder fails it goes as it is.
    fn render<F>(
        &self,
        root: &F,
        shared: &SharedServerState,
        target: &str,
        routes_itself: bool,
        gzip: bool,
    ) -> Option<(&'static str, Cow<'_, [u8]>, bool)>
    where
        F: Fn() -> ElementBuilder,
    {
        let path = route_path(target);
        let status = page_status(path, routes_itself)?;
        let page: Cow<'_, str> = match self {
            Page::Fixed { html, gzip: packed } => {
                return Some(match packed {
                    Some(packed) if gzip => (status, Cow::Borrowed(packed.as_slice()), true),
                    _ => (status, Cow::Borrowed(html.as_bytes()), false),
                });
            }
            Page::Ssr {
                head,
                mid,
                tail,
                exclude,
            } => {
                if exclude.iter().any(|p| p.matches(path).is_some()) {
                    Cow::Owned([head.as_str(), mid, tail].concat())
                } else {
                    let (html, css) = render_ssr(&root(), shared, path);
                    Cow::Owned([head.as_str(), &css, mid, &html, tail].concat())
                }
            }
        };
        if let Some(packed) = gzip
            .then(|| crate::compress::gzip(page.as_bytes()))
            .flatten()
        {
            return Some((status, Cow::Owned(packed), true));
        }
        let body = match page {
            Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
            Cow::Owned(text) => Cow::Owned(text.into_bytes()),
        };
        Some((status, body, false))
    }
}

/// The status of the page for `path`, or `None` when the app has no page
/// there and a short `404` (not the page) answers.
///
/// - With the built-in router: `200` for a path a route matches. Otherwise
///   `404` with the page when the app declared a not-found view
///   (`Router::not_found`), so it renders, and the short `404` when not.
/// - Without it, an app with `on_route` (`routes_itself`) routes every path
///   itself: `200` everywhere. An app with neither has one page, at `/`.
fn page_status(path: &str, routes_itself: bool) -> Option<&'static str> {
    match crate::router::installed_router() {
        Some(router) if router.match_path(path).is_some() => Some("200 OK"),
        Some(router) if router.has_not_found() => Some("404 Not Found"),
        Some(_) => None,
        None if routes_itself || path == "/" => Some("200 OK"),
        None => None,
    }
}

/// The route path of a request target, without query or fragment. Takes the
/// origin form (`/posts/x?ref=feed`) and the absolute form some proxies send
/// (`http://host/posts/x`).
fn route_path(target: &str) -> &str {
    let target = match target.split_once("://") {
        Some((scheme, rest)) if !scheme.contains(['/', '?', '#']) => {
            // The authority ends at the path, the query or the fragment.
            match rest.find(['/', '?', '#']) {
                Some(i) if rest[i..].starts_with('/') => &rest[i..],
                _ => "/",
            }
        }
        _ => target,
    };
    target.split(['?', '#']).next().unwrap_or("")
}

/// The static first paint of `root` at `path` and the CSS its classes need.
///
/// The router's outlet renders `path`. Regions over `#[storage(shared)]` state
/// render the current shared copy: it is the same for every visitor of the page.
/// Memory and persisted state belong to a connection or a session, which a
/// plain `GET` does not have yet, so their regions render the state's default;
/// the live render replaces the paint on the first WebSocket frame.
///
/// A region reading several states has each read resolved the same way —
/// `CurrentRoute` to the requested route, a shared read to its cache copy, a
/// memory read to its default — so e.g. a route + shared renderer paints both.
///
/// One pass over the tree, under the shared cache's read lock; the CSS rules
/// are formatted after it is released.
fn render_ssr(root: &ElementBuilder, shared: &SharedServerState, path: &str) -> (String, String) {
    let mut route = crate::router::CurrentRoute::default();
    if path.starts_with('/') {
        route.set_path(path);
    }
    let (html, keys) = {
        let cache = shared
            .shared_cache
            .read()
            .unwrap_or_else(|e| e.into_inner());
        let state_for = |read: &crate::builder::Read| -> Option<&dyn Any> {
            if read.type_id == TypeId::of::<crate::router::CurrentRoute>() {
                return Some(&route);
            }
            if read.storage != StorageType::Shared {
                return None;
            }
            let key = shared_cache_key(StorageType::Shared, read.table, "")?;
            cache.get(&key).map(|state| state.as_ref() as &dyn Any)
        };
        root.to_static_html_and_styles(&state_for)
    };
    let mut css = String::new();
    for key in keys {
        if let Some(rule) = key.to_css_rule() {
            css.push_str(&rule);
            css.push('\n');
        }
    }
    (html, css)
}

/// Bind a TCP listener with `SO_REUSEADDR` set.
///
/// Without this, a quick restart fails with "Address already in use" while
/// sockets from the previous process linger in `TIME_WAIT`. Returns a
/// non-blocking tokio listener (must be called inside the runtime).
fn bind_reusable(addr: SocketAddr) -> std::io::Result<TcpListener> {
    use socket2::{Domain, Protocol, Socket, Type};

    let domain = if addr.is_ipv4() {
        Domain::IPV4
    } else {
        Domain::IPV6
    };
    let socket = Socket::new(domain, Type::STREAM, Some(Protocol::TCP))?;
    socket.set_reuse_address(true)?;
    socket.bind(&addr.into())?;
    // Backlog sized for connection bursts; the OS clamps to its own max.
    socket.listen(1024)?;

    let std_listener: std::net::TcpListener = socket.into();
    std_listener.set_nonblocking(true)?;
    TcpListener::from_std(std_listener)
}

/// Returned by `run()` when both [`ServerWithRoot::auth`] and
/// [`ServerWithRoot::auth_with`] are configured: the two gates are exclusive, and
/// silently keeping one would leave the application believing in the other.
pub const AUTH_CONFLICT: &str = "rwire: both `.auth(user, password)` and `.auth_with(DelegatedAuth)` are configured; they are exclusive. Keep the form login (`auth`) or delegate to your identity provider (`auth_with`), not both.";

/// How long [`ServerWithRoot::run_until`] waits for open connections to close
/// before aborting them.
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// Auth session cookie name.
const AUTH_COOKIE: &str = "rwire_auth";
/// How long an issued login session stays valid.
const AUTH_TTL: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Form-login auth gate: the expected credential plus the set of issued,
/// unexpired session tokens (the cookie value clients present after logging in).
pub(crate) struct AuthGate {
    user: String,
    password: String,
    /// Optional brand/title shown on the login form.
    brand: Option<String>,
    /// A stable development session token. When set, it's accepted regardless of the in-memory
    /// token map (which resets on restart), so a rebuild doesn't log an open tab out. See
    /// [`ServerWithRoot::dev_session`].
    dev_token: Option<String>,
    tokens: std::sync::Mutex<HashMap<String, std::time::Instant>>,
}

impl AuthGate {
    fn new(user: String, password: String) -> Self {
        Self {
            user,
            password,
            brand: None,
            dev_token: None,
            tokens: std::sync::Mutex::new(HashMap::new()),
        }
    }

    /// Whether the request carries a valid, unexpired session cookie.
    fn has_session(&self, request: &str) -> bool {
        let Some(token) = cookie_value(request, AUTH_COOKIE) else {
            return false;
        };
        // A configured dev session token is always valid: it isn't kept in the in-memory map, so
        // it survives a server restart and an open tab stays logged in across a rebuild.
        if self.dev_token.as_deref() == Some(token.as_str()) {
            return true;
        }
        let mut tokens = self
            .tokens
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        tokens.retain(|_, issued| issued.elapsed() < AUTH_TTL);
        tokens.contains_key(&token)
    }

    /// Validate posted credentials; on success, issue and store a session token.
    /// Both field comparisons run regardless of the first, so timing does not
    /// reveal which field was wrong.
    fn login(&self, body: &str) -> Option<String> {
        let mut user = None;
        let mut password = None;
        for pair in body.split('&') {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            match key {
                "username" => user = Some(url_decode(value)),
                "password" => password = Some(url_decode(value)),
                _ => {}
            }
        }
        let user_ok = ct_eq(user?.as_bytes(), self.user.as_bytes());
        let pass_ok = ct_eq(password?.as_bytes(), self.password.as_bytes());
        if user_ok & pass_ok {
            // In dev-session mode, issue the stable token so the cookie keeps working across
            // restarts; otherwise a fresh random token tracked in memory.
            let token = self.dev_token.clone().unwrap_or_else(generate_token);
            self.tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .insert(token.clone(), std::time::Instant::now());
            Some(token)
        } else {
            None
        }
    }

    /// Invalidate the session presented by this request, if any.
    fn logout(&self, request: &str) {
        if let Some(token) = cookie_value(request, AUTH_COOKIE) {
            self.tokens
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(&token);
        }
    }
}

/// Constant-time byte equality (avoids leaking the credential via timing).
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The cookie in which the runtime keeps a theme mode picked during a visit.
pub(crate) const MODE_COOKIE: &str = "rw_mode";

/// `initial_theme` in the mode of the request's [`MODE_COOKIE`], if it names one.
fn theme_in_visitor_mode(
    initial_theme: Option<Arc<crate::theme::Theme>>,
    request: &str,
) -> Option<Arc<crate::theme::Theme>> {
    let theme = initial_theme?;
    let picked = cookie_value(request, MODE_COOKIE)
        .and_then(|v| crate::theme::ThemeMode::parse(&v))
        .filter(|m| *m != theme.mode);
    Some(match picked {
        Some(mode) => {
            let mut t = (*theme).clone();
            t.mode = mode;
            Arc::new(t)
        }
        None => theme,
    })
}

/// Extract a cookie value by name from a raw HTTP request.
fn cookie_value(request: &str, name: &str) -> Option<String> {
    let header = extract_cookie_from_request(request)?;
    for part in header.split(';') {
        if let Some(rest) = part.trim().strip_prefix(name) {
            if let Some(value) = rest.strip_prefix('=') {
                return Some(value.trim().to_string());
            }
        }
    }
    None
}

/// Percent-decode an `application/x-www-form-urlencoded` field value.
pub(crate) fn url_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hi = char::from(bytes[i + 1]).to_digit(16);
                let lo = char::from(bytes[i + 2]).to_digit(16);
                if let (Some(hi), Some(lo)) = (hi, lo) {
                    out.push((hi * 16 + lo) as u8);
                    i += 3;
                } else {
                    out.push(bytes[i]);
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Mint a 256-bit random session token (hex) from the OS CSPRNG. Falls back to a
/// weaker time-based token only if `/dev/urandom` is unavailable.
fn generate_token() -> String {
    use std::fmt::Write as _;
    use std::io::Read as _;
    let mut buf = [0u8; 32];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .is_ok()
    {
        let mut token = String::with_capacity(64);
        for byte in buf {
            let _ = write!(token, "{byte:02x}");
        }
        token
    } else {
        crate::session::SessionId::generate().as_str().to_string()
    }
}

/// Parse the method and path from the request line (`"GET /path HTTP/1.1"`).
fn request_line(request: &str) -> (&str, &str) {
    let line = request.lines().next().unwrap_or("");
    let mut parts = line.split(' ');
    (parts.next().unwrap_or(""), parts.next().unwrap_or(""))
}

/// The log line for a page request refused by the delegated gate: a refused
/// credential, or an outage of the validator (it failed, timed out or no slot
/// freed up in time), which says nothing about the credential.
fn delegated_refusal_log(outage: bool) -> &'static str {
    if outage {
        "delegated auth: validator unavailable (outage or timeout), request sent to login"
    } else {
        "delegated auth: credential refused, sent to login"
    }
}

/// Whether the request is for the Prometheus export: `GET` or `HEAD` of
/// `/metrics`, with or without a query. `Some(true)` for `HEAD` (head only).
fn metrics_request(request: &str) -> Option<bool> {
    let (method, path) = request_line(request);
    let bare = path.split('?').next().unwrap_or(path);
    match (method, bare) {
        ("GET", "/metrics") => Some(false),
        ("HEAD", "/metrics") => Some(true),
        _ => None,
    }
}

/// The Prometheus export, with the registry's live connection count; only
/// its head when `head_only`.
async fn serve_metrics_endpoint(
    stream: TcpStream,
    registry: &ConnectionRegistry,
    metrics: &Metrics,
    head_only: bool,
) -> std::io::Result<()> {
    metrics
        .active_connections
        .set(registry.total_connections() as u64);
    crate::health::serve_metrics_response(stream, &metrics.to_prometheus(), head_only).await
}

/// Answer a `GET` / `HEAD` for a file of one of `dirs` that `eligible` accepts.
/// Returns whether the request was answered (the stream is then done).
async fn serve_asset_dir(
    stream: &mut TcpStream,
    peeked: usize,
    request: &str,
    dirs: &[crate::asset_dir::AssetDir],
    eligible: impl Fn(&crate::asset_dir::AssetDir) -> bool,
) -> bool {
    let (method, target) = request_line(request);
    if method != "GET" && method != "HEAD" {
        return false;
    }
    let path = target.split(['?', '#']).next().unwrap_or("");
    let Some((dir, rest)) = dirs
        .iter()
        .filter(|d| eligible(d))
        .find_map(|d| d.claims(path).map(|rest| (d, rest)))
    else {
        return false;
    };
    let mut drain = vec![0u8; peeked];
    let _ = stream.read_exact(&mut drain).await;
    if let Err(e) = crate::asset_dir::serve(
        stream,
        &dir.dir,
        rest,
        request,
        method == "HEAD",
        dir.public,
    )
    .await
    {
        eprintln!("asset folder {}: {e}", dir.prefix);
    }
    true
}

/// Proxy a matched request to a local upstream port (P2), streaming both directions until either
/// side closes. `head` is the client's already-drained request head; its first line is rewritten to
/// strip `prefix` so the upstream sees a root-relative path. A WebSocket upgrade needs no special
/// handling — once the head is forwarded, frames are just bytes the pump copies each way.
async fn serve_proxy(mut stream: TcpStream, head: Vec<u8>, port: u16, prefix: &str) {
    let mut upstream = match TcpStream::connect(("127.0.0.1", port)).await {
        Ok(upstream) => upstream,
        Err(_) => {
            // A human clicked a link to a service that resolved but isn't answering — a page,
            // not JSON (this is a browser navigation, not a health probe).
            let _ = crate::health::serve_unavailable_page(
                stream,
                "The service behind this link isn't responding — it may be restarting. \
                 Try again from the page that linked here.",
            )
            .await;
            return;
        }
    };
    let rewritten = rewrite_proxy_head(&head, prefix);
    if upstream.write_all(&rewritten).await.is_err() {
        return;
    }
    let _ = upstream.flush().await;

    // Pump both directions concurrently; the first to reach EOF (upstream closing after an HTTP
    // response, or either side closing a WebSocket) ends the exchange. The inner scope drops both
    // copy futures — releasing their borrows on `stream` — before the final flush.
    {
        let (mut client_read, mut client_write) = stream.split();
        let (mut upstream_read, mut upstream_write) = upstream.split();
        let to_upstream = tokio::io::copy(&mut client_read, &mut upstream_write);
        let to_client = tokio::io::copy(&mut upstream_read, &mut client_write);
        futures::pin_mut!(to_upstream, to_client);
        let _ = futures::future::select(to_upstream, to_client).await;
    }
    let _ = stream.flush().await;
}

/// Rewrite a proxied request's first line to strip the `prefix` path segment, so the upstream app
/// sees a root-relative path (`/preview/<id>/foo` → `/foo`; the bare prefix → `/`). All other bytes
/// (headers, any body already read) are preserved verbatim; a malformed head is passed through.
fn rewrite_proxy_head(head: &[u8], prefix: &str) -> Vec<u8> {
    let Some(eol) = head.windows(2).position(|w| w == b"\r\n") else {
        return head.to_vec();
    };
    let line = String::from_utf8_lossy(&head[..eol]);
    let mut parts = line.splitn(3, ' ');
    let (Some(method), Some(path), Some(version)) = (parts.next(), parts.next(), parts.next())
    else {
        return head.to_vec();
    };
    let stripped = path.strip_prefix(prefix).unwrap_or(path);
    let new_path = if stripped.is_empty() { "/" } else { stripped };
    let mut out = format!("{method} {new_path} {version}").into_bytes();
    out.extend_from_slice(&head[eol..]);
    out
}

/// Read the rest of a request (head + declared body), given the bytes already
/// peeked. Used by the gates that must judge a submitted form.
async fn read_request(stream: &mut TcpStream, peeked: &str, n: usize) -> String {
    let mut request = peeked.to_string();
    let mut buf = vec![0u8; n];
    if stream.read_exact(&mut buf).await.is_ok() {
        // `read_exact` only succeeds on `n` bytes; the peeked slice is the same
        // prefix, so keep the longer of the two.
    }
    let mut chunk = [0u8; 4096];
    loop {
        let complete = request
            .split_once("\r\n\r\n")
            .map(|(head, body)| {
                let want = header_value(head, "content-length")
                    .and_then(|v| v.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                body.len() >= want
            })
            .unwrap_or(false);
        if complete {
            break;
        }
        match stream.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            Ok(k) => request.push_str(&String::from_utf8_lossy(&chunk[..k])),
        }
    }
    request
}

/// Where a successful login sends the browser: `next` from the query string,
/// else from the form, when it is a path on this app (never an absolute or
/// protocol-relative URL); `/` otherwise.
fn login_target(query: &str, form: Option<&str>) -> String {
    let from_query = query
        .split('&')
        .find_map(|pair| pair.strip_prefix("next="))
        .map(url_decode);
    for candidate in [from_query.as_deref(), form].into_iter().flatten() {
        let path = url_decode(candidate);
        if path.starts_with('/') && !path.starts_with("//") {
            return path;
        }
    }
    "/".to_string()
}

/// Return the body that follows the header terminator, if present.
fn request_body(request: &str) -> &str {
    request.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}

/// Extract Cookie header value from HTTP request.
/// Case-insensitive single-header lookup in a raw request head.
fn header_value(request: &str, name: &str) -> Option<String> {
    for line in request.lines().skip(1) {
        if let Some((n, v)) = line.split_once(':') {
            if n.trim().eq_ignore_ascii_case(name) {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// Host[:port] equality with default ports (80/443) stripped, case-insensitive.
fn host_eq(a: &str, b: &str) -> bool {
    let norm = |h: &str| {
        let h = h.trim().to_ascii_lowercase();
        h.trim_end_matches(":443")
            .trim_end_matches(":80")
            .to_string()
    };
    !a.trim().is_empty() && norm(a) == norm(b)
}

/// Whether a WebSocket handshake's `Origin` may connect (T2, CSWSH defense).
///
/// Same-origin (the Origin's host[:port] matching the request `Host`) always
/// passes; anything else must be in `allowed` (full origin strings). Requests
/// WITHOUT an Origin header are not routed here — non-browser clients don't
/// send one, and browsers always do.
fn origin_allowed(origin: &str, host: Option<&str>, allowed: &[String]) -> bool {
    let origin = origin.trim().trim_end_matches('/');
    if allowed
        .iter()
        .any(|a| a.trim_end_matches('/').eq_ignore_ascii_case(origin))
    {
        return true;
    }
    let origin_lc = origin.to_ascii_lowercase();
    let origin_host = origin_lc
        .strip_prefix("https://")
        .or_else(|| origin_lc.strip_prefix("http://"))
        .unwrap_or("");
    match host {
        Some(h) => host_eq(origin_host, h),
        None => false,
    }
}

fn extract_cookie_from_request(request: &str) -> Option<String> {
    for line in request.lines() {
        if line.len() >= 7 && line[..7].eq_ignore_ascii_case("cookie:") {
            return Some(line[7..].trim().to_string());
        }
    }
    None
}

/// True if the client-facing connection is HTTPS, per the `X-Forwarded-Proto`
/// header a TLS-terminating proxy sets.
///
/// rwire serves plain HTTP itself, so this header is the signal used to decide
/// whether the session cookie should carry `Secure` (the cookie must not be
/// `Secure` over plain HTTP or the browser drops it). A proxy chain may send a
/// comma-separated list; the first (original client) value is authoritative.
fn forwarded_https(request: &str) -> bool {
    for line in request.lines() {
        if let Some((name, value)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("x-forwarded-proto") {
                let proto = value.split(',').next().unwrap_or("").trim();
                return proto.eq_ignore_ascii_case("https");
            }
        }
    }
    false
}

/// The `Set-Cookie` value of the login cookie: `Secure` when the client-facing
/// connection is HTTPS (the same rule as the session cookie), else the browser
/// would send it over plain HTTP too. `max_age` 0 clears it (logout).
fn auth_cookie(token: &str, max_age: u64, secure: bool) -> String {
    let mut cookie =
        format!("{AUTH_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}");
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

/// Build the capsule config used to render the static login page: the app theme
/// (for `:root` vars) plus the composite classes, so the login uses the design
/// system. Cheap enough to build per login-page render (a rare request).
fn login_capsule_config(
    initial_theme: &Option<Arc<crate::theme::Theme>>,
    composite_table: &crate::style_groups::CompositeTable,
) -> CapsuleConfig {
    let mut config = CapsuleConfig::new();
    if let Some(theme) = initial_theme {
        config = config.theme((**theme).clone());
    }
    config.with_composite_css(composite_table.generate_css())
}

/// Vendored lazy runtime extensions, served at `/_rw/ext/{name}.js` and
/// dynamic-imported by the core loader on a MOD_DEF hint. Same single-binary
/// vendoring as the core runtime artifact; `npm run sync` is the write path.
/// A vendored extension module and its gzipped copy, built on first request.
struct CoreExt {
    body: &'static str,
    packed: std::sync::OnceLock<Option<Vec<u8>>>,
}

static EXT_VIM: CoreExt = CoreExt {
    body: include_str!("../assets/ext/vim.min.js"),
    packed: std::sync::OnceLock::new(),
};
static EXT_A11Y: CoreExt = CoreExt {
    body: include_str!("../assets/ext/a11y.min.js"),
    packed: std::sync::OnceLock::new(),
};

async fn serve_ext_module(
    stream: TcpStream,
    module: &'static CoreExt,
    gzip: bool,
) -> std::io::Result<()> {
    // Each bundled module is gzipped once, on its first request.
    let packed = gzip
        .then(|| {
            module
                .packed
                .get_or_init(|| crate::compress::gzip(module.body.as_bytes()))
        })
        .and_then(Option::as_deref);
    crate::health::serve_static_encoded(
        stream,
        "text/javascript; charset=utf-8",
        packed.unwrap_or(module.body.as_bytes()),
        "no-cache",
        packed.is_some(),
        true,
    )
    .await
}

/// An extension socket's handshake, past the gates and the Origin check:
/// admission, upgrade, then the ticket (closed with
/// [`crate::ext_socket::CLOSE_TICKET_REFUSED`] unless it is valid for this
/// path, session and identity), then the route's handler.
#[allow(clippy::too_many_arguments)]
async fn serve_ext_socket(
    stream: TcpStream,
    peer_addr: SocketAddr,
    route: &crate::ext_socket::ExtSocketRoute,
    ticket: Option<String>,
    session: Option<String>,
    identity: Option<crate::delegated_auth::Identity>,
    shared: Arc<SharedServerState>,
    registry: &ConnectionRegistry,
    config: &ServerConfig,
    metrics: &Metrics,
) {
    let ip = peer_addr.ip();
    if let Err(reason) =
        registry.check_admission(ip, config.max_connections, config.max_connections_per_ip)
    {
        let why = match reason {
            AdmissionError::AtCapacity => "at_capacity",
            AdmissionError::TooManyFromIp => "too_many_from_ip",
        };
        metrics.connections_rejected.inc();
        let _ = crate::health::serve_unavailable(stream, why).await;
        return;
    }
    let _conn_guard = registry.register(ip);
    let ws_config = WebSocketConfig {
        max_message_size: Some(MAX_WS_MESSAGE_SIZE),
        max_frame_size: Some(MAX_WS_FRAME_SIZE),
        ..Default::default()
    };
    let mut ws = match accept_async_with_config(stream, Some(ws_config)).await {
        Ok(ws) => ws,
        Err(e) => {
            eprintln!("[{peer_addr}] {} handshake failed: {e}", route.path);
            return;
        }
    };
    let claim = ticket
        .and_then(|t| shared.tickets.redeem(&t, &route.path))
        .filter(|c| crate::ext_socket::claim_matches(c, session.as_deref(), identity.as_ref()));
    let Some(claim) = claim else {
        println!("[{peer_addr}] {} rejected: ticket refused", route.path);
        metrics.connections_rejected.inc();
        let _ = ws
            .close(Some(tokio_tungstenite::tungstenite::protocol::CloseFrame {
                code: crate::ext_socket::CLOSE_TICKET_REFUSED.into(),
                reason: "ticket refused".into(),
            }))
            .await;
        return;
    };
    (route.handler)(crate::ext_socket::ExtSocket::new(
        ws, peer_addr, claim, shared,
    ))
    .await;
}

#[allow(clippy::too_many_arguments)]
async fn handle_client<F>(
    mut stream: TcpStream,
    peer_addr: SocketAddr,
    root: Arc<F>,
    capsule: Arc<Pages>,
    shared: Arc<SharedServerState>,
    route_handler: Option<Arc<HandlerFn>>,
    initial_theme: Option<Arc<crate::theme::Theme>>,
    composite_table: Arc<crate::style_groups::CompositeTable>,
    auth: Arc<Option<AuthGate>>,
    delegated: Option<Arc<crate::delegated_auth::DelegatedAuth>>,
    registry: Arc<ConnectionRegistry>,
    config: Arc<ServerConfig>,
    metrics: Arc<Metrics>,
    pwa_assets: Option<Arc<crate::pwa::PwaAssets>>,
    assets: Arc<ServedFiles>,
) where
    F: Fn() -> ElementBuilder + Send + Sync + 'static,
{
    // Peek at the first bytes to detect request type
    let mut peek_buf = [0u8; 4096];
    let n = match stream.peek(&mut peek_buf).await {
        Ok(n) => n,
        Err(e) => {
            eprintln!("[{}] Failed to peek: {}", peer_addr, e);
            return;
        }
    };

    let peek_str = String::from_utf8_lossy(&peek_buf[..n]);

    // The mode the visitor picked on an earlier visit (the `rw_mode` cookie the
    // runtime keeps) replaces the app's initial mode, for the page and the
    // connection alike.
    let initial_theme = theme_in_visitor_mode(initial_theme, &peek_str);

    // Health/readiness probes: answered before auth and admission so load
    // balancers and orchestrators can reach them without a session and even
    // while the server is at capacity.
    if peek_str.starts_with("GET ") {
        let (_, path) = request_line(&peek_str);
        let bare = path.split('?').next().unwrap_or(path);
        let core_ext = match bare {
            "/_rw/ext/vim.js" => Some(&EXT_VIM),
            "/_rw/ext/a11y.js" => Some(&EXT_A11Y),
            _ => None,
        };
        if let Some(module) = core_ext {
            let mut drain = vec![0u8; n];
            let _ = stream.read_exact(&mut drain).await;
            let gzip = crate::compress::accepts_gzip(&peek_str);
            if let Err(e) = serve_ext_module(stream, module, gzip).await {
                eprintln!("[{}] ext module error: {}", peer_addr, e);
            }
            return;
        }
        // The application's own files.
        if let Some(a) = assets.assets.iter().find(|a| a.path == bare) {
            let mut drain = vec![0u8; n];
            let _ = stream.read_exact(&mut drain).await;
            let packed = a
                .gzip
                .as_deref()
                .filter(|_| crate::compress::accepts_gzip(&peek_str));
            let sent = crate::health::serve_static_encoded(
                stream,
                &a.content_type,
                packed.unwrap_or(&a.body),
                a.cache,
                packed.is_some(),
                a.gzip.is_some(),
            );
            if let Err(e) = sent.await {
                eprintln!("[{}] {} error: {}", peer_addr, bare, e);
            }
            return;
        }
        if path == "/health" || path == "/ready" {
            let mut drain = vec![0u8; n];
            let _ = stream.read_exact(&mut drain).await;
            let max = config.max_connections;
            let result = match path {
                "/health" => crate::health::serve_health(stream, &registry, max).await,
                _ => crate::health::serve_ready(stream, &registry, max).await,
            };
            if let Err(e) = result {
                eprintln!("[{}] {} endpoint error: {}", peer_addr, path, e);
            }
            return;
        }
    }

    // `/metrics` is public without a gate, or when the config says so;
    // otherwise it is served past the gate (below), matched the same way.
    let metrics_public = config.public_metrics || (auth.is_none() && delegated.is_none());
    if metrics_public {
        if let Some(head_only) = metrics_request(&peek_str) {
            let mut drain = vec![0u8; n];
            let _ = stream.read_exact(&mut drain).await;
            if let Err(e) = serve_metrics_endpoint(stream, &registry, &metrics, head_only).await {
                eprintln!("[{}] /metrics endpoint error: {}", peer_addr, e);
            }
            return;
        }
    }

    // Asset folders: the public ones before the auth gates, the others after.
    let gated = auth.is_some() || delegated.is_some();
    if serve_asset_dir(&mut stream, n, &peek_str, &assets.dirs, |d| {
        d.public || !gated
    })
    .await
    {
        return;
    }

    // PWA assets (manifest, service worker, icons): served before auth so the
    // browser can fetch them to evaluate installability without a session.
    if let Some(pwa) = &pwa_assets {
        if peek_str.starts_with("GET ") {
            let (_, path) = request_line(&peek_str);
            let served: Option<(&str, &[u8])> = match path {
                "/manifest.webmanifest" => {
                    Some(("application/manifest+json", pwa.manifest.as_bytes()))
                }
                "/sw.js" => Some(("text/javascript", pwa.service_worker.as_bytes())),
                p => pwa
                    .icons
                    .iter()
                    .find(|(ip, _, _)| ip == p)
                    .map(|(_, mime, bytes)| (*mime, bytes.as_ref())),
            };
            if let Some((ctype, bytes)) = served {
                let mut drain = vec![0u8; n];
                let _ = stream.read_exact(&mut drain).await;
                if let Err(e) = crate::health::serve_static(stream, ctype, bytes).await {
                    eprintln!("[{}] {} error: {}", peer_addr, path, e);
                }
                return;
            }
        }
    }

    // Auth gate (page + WebSocket): handle the login lifecycle and reject any
    // request that lacks a valid session cookie.
    if let Some(gate) = auth.as_ref() {
        let (method, path) = request_line(&peek_str);
        let is_ws = capsule::is_websocket_upgrade(&peek_str);

        if method == "POST" && path == "/login" {
            // Drain the request (headers + form body) before responding. The
            // peek only reflects the bytes available *so far*: consume them,
            // then keep reading until the head is closed and the declared
            // body is complete — the form body may arrive after the head.
            let mut buf = vec![0u8; n];
            let _ = stream.read_exact(&mut buf).await;
            let mut request = String::from_utf8_lossy(&buf).into_owned();
            let mut chunk = [0u8; 4096];
            loop {
                let complete = request
                    .split_once("\r\n\r\n")
                    .map(|(head, body)| {
                        let want = header_value(head, "content-length")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                            .unwrap_or(0);
                        body.len() >= want
                    })
                    .unwrap_or(false);
                if complete {
                    break;
                }
                match stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(k) => {
                        request.push_str(&String::from_utf8_lossy(&chunk[..k]));
                    }
                }
            }
            if let Some(token) = gate.login(request_body(&request)) {
                println!("[{peer_addr}] login OK");
                let secure = config.secure_cookies || forwarded_https(&request);
                let cookie = auth_cookie(&token, AUTH_TTL.as_secs(), secure);
                let _ = capsule::serve_redirect(stream, "/", Some(&cookie)).await;
            } else {
                println!("[{peer_addr}] login failed");
                let config = login_capsule_config(&initial_theme, &composite_table);
                let _ = capsule::serve_login(stream, true, gate.brand.as_deref(), &config).await;
            }
            return;
        }

        if method == "GET" && path == "/logout" {
            gate.logout(&peek_str);
            // Drain the head (it may be larger than the first peek, and a
            // fragmented read would leave read_exact waiting forever).
            let mut buf = vec![0u8; n];
            let _ = stream.read_exact(&mut buf).await;
            let mut drained = String::from_utf8_lossy(&buf).into_owned();
            let mut chunk = [0u8; 4096];
            while !drained.contains("\r\n\r\n") {
                match stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(k) => drained.push_str(&String::from_utf8_lossy(&chunk[..k])),
                }
                if drained.len() > 64 * 1024 {
                    break;
                }
            }
            let secure = config.secure_cookies || forwarded_https(&peek_str);
            let expired = auth_cookie("", 0, secure);
            let _ = capsule::serve_redirect(stream, "/", Some(&expired)).await;
            return;
        }

        if !gate.has_session(&peek_str) {
            if is_ws {
                // Expected and benign: a still-open tab from a previous run (tokens are
                // in-memory and reset on restart, or expired) auto-reconnects its socket.
                // The client probes and reloads to the login form on repeated rejects,
                // so this isn't logged to avoid noise.
                let _ = capsule::serve_unauthorized(stream).await;
            } else {
                let mut buf = vec![0u8; n];
                let _ = stream.read_exact(&mut buf).await;
                let config = login_capsule_config(&initial_theme, &composite_table);
                let _ = capsule::serve_login(stream, false, gate.brand.as_deref(), &config).await;
            }
            return;
        }
        // Valid session: fall through to normal capsule/WebSocket handling.
    }

    // Delegated auth gate (page + WebSocket): the application's validator decides
    // who the request belongs to. Without an identity, a page goes to the external
    // login URL and a handshake gets 401. The cookie is never logged.
    let mut identity = None;
    if let Some(delegated) = delegated.as_ref() {
        // rwire's own login form, when the app configured one: the app judges
        // the submitted fields, rwire stores the session value it returns.
        if delegated.serves_login_form() {
            let (method, path) = request_line(&peek_str);
            let (bare, query) = path.split_once('?').unwrap_or((path, ""));
            if method == "POST" && bare == "/login" {
                let request = read_request(&mut stream, &peek_str, n).await;
                let config = login_capsule_config(&initial_theme, &composite_table);
                let body = request_body(&request).to_string();
                // `next` comes from the query string, or from a hidden form
                // field (what a form posting to `/login` can carry).
                let wanted = crate::delegated_auth::LoginForm::parse(&body)
                    .field("next")
                    .map(str::to_string);
                match delegated.submit_login(&body).await {
                    Ok(value) => {
                        println!("[{peer_addr}] login OK");
                        let cookie = format!(
                            "{}={value}; Path=/; HttpOnly; SameSite=Lax",
                            delegated.cookie_name()
                        );
                        let next = login_target(query, wanted.as_deref());
                        let _ = capsule::serve_redirect(stream, &next, Some(&cookie)).await;
                    }
                    Err(message) => {
                        println!("[{peer_addr}] login failed");
                        match delegated.login_page_for(Some(&message)) {
                            Some(page) => {
                                let _ =
                                    capsule::serve_app_page(stream, &page, "Connexion", &config)
                                        .await;
                            }
                            None => {
                                let _ = capsule::serve_login(stream, true, None, &config).await;
                            }
                        }
                    }
                }
                return;
            }
            if (method == "GET" || method == "POST") && bare == "/logout" {
                // The cookie's value goes to the app before it is cleared: the
                // authority can retire the session it handed out (a hub
                // deleting it) instead of leaving it valid until it expires.
                let value = crate::delegated_auth::AuthRequest::from_head(&peek_str)
                    .cookie(delegated.cookie_name())
                    .map(str::to_string);
                let _ = read_request(&mut stream, &peek_str, n).await;
                if let Some(value) = value.filter(|v| !v.is_empty()) {
                    delegated.sign_out(&value).await;
                }
                let expired = format!(
                    "{}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
                    delegated.cookie_name()
                );
                let _ = capsule::serve_redirect(stream, "/login", Some(&expired)).await;
                return;
            }
        }
        // A handshake the admission caps would refuse is refused before its
        // credential costs a validation (the caps are checked again, and the
        // connection registered, after the gate).
        if capsule::is_websocket_upgrade(&peek_str) {
            if let Err(reason) = registry.check_admission(
                peer_addr.ip(),
                config.max_connections,
                config.max_connections_per_ip,
            ) {
                let why = match reason {
                    AdmissionError::AtCapacity => "at_capacity",
                    AdmissionError::TooManyFromIp => "too_many_from_ip",
                };
                metrics.connections_rejected.inc();
                let _ = crate::health::serve_unavailable(stream, why).await;
                return;
            }
        }
        match delegated.verdict(&peek_str).await {
            crate::delegated_auth::Validation::Valid(found) => identity = Some(found),
            failed => {
                if capsule::is_websocket_upgrade(&peek_str) {
                    // As with the form gate, a stale tab's reconnects are expected:
                    // the client reloads after repeated rejects and lands on the login.
                    let _ = capsule::serve_unauthorized(stream).await;
                } else if delegated.serves_login_form() {
                    // The app's login form is rwire's page: show it in place (200),
                    // never a redirect loop through it.
                    let _ = read_request(&mut stream, &peek_str, n).await;
                    let config = login_capsule_config(&initial_theme, &composite_table);
                    match delegated.login_page_for(None) {
                        Some(page) => {
                            let _ =
                                capsule::serve_app_page(stream, &page, "Connexion", &config).await;
                        }
                        None => {
                            let _ = capsule::serve_login(stream, false, None, &config).await;
                        }
                    }
                } else {
                    let (_, path) = request_line(&peek_str);
                    let host = header_value(&peek_str, "host");
                    let target = delegated.login_redirect(path, host.as_deref());
                    let mut buf = vec![0u8; n];
                    let _ = stream.read_exact(&mut buf).await;
                    // An anonymous visit is routine: not logged. A refused cookie
                    // and an unreachable validator are, each at most once a
                    // minute (a flood of forged cookies must not flood the log).
                    if delegated.has_credential(&peek_str) {
                        static LAST_REFUSED: AtomicU64 = AtomicU64::new(0);
                        static LAST_OUTAGE: AtomicU64 = AtomicU64::new(0);
                        let outage =
                            matches!(failed, crate::delegated_auth::Validation::Unavailable);
                        let last = if outage { &LAST_OUTAGE } else { &LAST_REFUSED };
                        let now = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_secs());
                        if now >= last.load(Ordering::Relaxed) + 60 {
                            last.store(now, Ordering::Relaxed);
                            println!("[{peer_addr}] {}", delegated_refusal_log(outage));
                        }
                    }
                    let _ = match target {
                        Some(location) => capsule::serve_redirect(stream, &location, None).await,
                        None => capsule::serve_unauthorized(stream).await,
                    };
                }
                return;
            }
        }
    }

    // `/metrics` behind a gate: the request got through it.
    if let Some(head_only) = metrics_request(&peek_str) {
        let mut drain = vec![0u8; n];
        let _ = stream.read_exact(&mut drain).await;
        if let Err(e) = serve_metrics_endpoint(stream, &registry, &metrics, head_only).await {
            eprintln!("[{}] /metrics endpoint error: {}", peer_addr, e);
        }
        return;
    }

    if serve_asset_dir(&mut stream, n, &peek_str, &assets.dirs, |d| !d.public).await {
        return;
    }

    // Reverse-proxy gate (after auth, so previews inherit the gate): a matched path forwards to a
    // pooled local port, streaming both directions — a WebSocket upgrade rides through as raw
    // bytes. A path the resolver claims without a live upstream gets the human 503 page — never
    // the app shell (see `ProxyDecision::Gone`).
    if let Some(resolver) = config.proxy.as_ref() {
        let (_, path) = request_line(&peek_str);
        match resolver.resolve(path) {
            Some(crate::config::ProxyDecision::Forward { port, prefix }) => {
                let mut head = vec![0u8; n];
                if stream.read_exact(&mut head).await.is_ok() {
                    serve_proxy(stream, head, port, &prefix).await;
                }
                return;
            }
            Some(crate::config::ProxyDecision::Gone { message }) => {
                let _ = crate::health::serve_unavailable_page(stream, &message).await;
                return;
            }
            None => {}
        }
    }

    // Extract the session ID from the cookie, but only trust it if it has the
    // exact format we mint (32 hex chars). A missing, malformed, or crafted value
    // (e.g. one containing `:` to confuse the persisted-state cache key, or an
    // attempt at session fixation) yields a fresh server-generated id instead.
    let (session_id, is_new_session) = match extract_cookie_from_request(&peek_str)
        .and_then(|c| SessionId::from_cookie(&c))
        .filter(|sid| sid.is_valid_format())
    {
        Some(sid) => {
            println!("[{}] Found session: {}", peer_addr, sid);
            (sid, false)
        }
        None => {
            let sid = SessionId::generate();
            println!("[{}] New session: {}", peer_addr, sid);
            (sid, true)
        }
    };

    // Check if this is a WebSocket upgrade request
    if capsule::is_websocket_upgrade(&peek_str) {
        // Origin gate (CSWSH defense): a browser handshake carries an Origin
        // header; reject it unless same-origin with the request Host or in the
        // configured allowlist. Origin-less (non-browser) handshakes pass.
        if let Some(origin) = header_value(&peek_str, "origin") {
            let host = header_value(&peek_str, "host");
            if !origin_allowed(&origin, host.as_deref(), &config.allowed_origins) {
                println!(
                    "[{}] WebSocket rejected: cross_origin ({})",
                    peer_addr, origin
                );
                metrics.connections_rejected.inc();
                let _ = crate::health::serve_forbidden(stream, "cross_origin").await;
                return;
            }
        }
        // An extension's own socket: same gates, then its ticket decides.
        let target = request_line(&peek_str).1;
        let bare = target.split('?').next().unwrap_or(target);
        if let Some(route) = assets.sockets.iter().find(|r| r.path == bare) {
            let session = (!is_new_session).then(|| session_id.as_str().to_string());
            let ticket = crate::ext_socket::ticket_of(target).map(str::to_string);
            serve_ext_socket(
                stream, peer_addr, route, ticket, session, identity, shared, &registry, &config,
                &metrics,
            )
            .await;
            return;
        }
        // Admission control: enforce total and per-IP connection caps before
        // spawning the (long-lived, stateful) WebSocket session. Rejected clients
        // get a 503 instead of an upgrade.
        let ip = peer_addr.ip();
        if let Err(reason) =
            registry.check_admission(ip, config.max_connections, config.max_connections_per_ip)
        {
            let why = match reason {
                AdmissionError::AtCapacity => "at_capacity",
                AdmissionError::TooManyFromIp => "too_many_from_ip",
            };
            println!("[{}] WebSocket rejected: {}", peer_addr, why);
            metrics.connections_rejected.inc();
            let _ = crate::health::serve_unavailable(stream, why).await;
            return;
        }
        // Held for the lifetime of the connection; the guard decrements the
        // registry counts on drop (normal close, error, or panic).
        let _conn_guard = registry.register(ip);
        metrics.connections_total.inc();

        println!("[{}] WebSocket connection", peer_addr);
        // Bound incoming message/frame size so a malicious client can't make the
        // WebSocket layer buffer a huge frame before our 64KB protocol decode runs.
        // These limit reads only (server→client DOM messages are unaffected).
        let ws_config = WebSocketConfig {
            max_message_size: Some(MAX_WS_MESSAGE_SIZE),
            max_frame_size: Some(MAX_WS_FRAME_SIZE),
            ..Default::default()
        };
        match accept_async_with_config(stream, Some(ws_config)).await {
            Ok(ws_stream) => {
                if let Err(e) = crate::ext_socket::with_scope(handle_websocket(
                    ws_stream,
                    peer_addr,
                    ConnContext {
                        root,
                        shared,
                        session_id,
                        route_handler,
                        initial_theme,
                        composite_table,
                        metrics,
                        identity,
                        revalidate: delegated.map(|d| {
                            let head = d.revalidation_head(&peek_str);
                            (d, head)
                        }),
                        idle_timeout: config.idle_timeout,
                    },
                ))
                .await
                {
                    eprintln!("[{}] Connection error: {}", peer_addr, e);
                }
            }
            Err(e) => {
                eprintln!("[{}] WebSocket handshake failed: {}", peer_addr, e);
            }
        }
        println!("[{}] WebSocket closed", peer_addr);
    } else if peek_str.starts_with("GET ") {
        // Consume the request data first
        let mut request_buf = vec![0u8; n];
        if let Err(e) = stream.read_exact(&mut request_buf).await {
            eprintln!("[{}] Failed to read request: {}", peer_addr, e);
            return;
        }

        // Serve capsule HTML (CSS is embedded in <style> tag)
        println!("[{}] HTTP request - serving capsule", peer_addr);
        // PWA installs need a secure context. Warn once if a non-loopback client is
        // reaching us over plain HTTP while PWA is enabled (localhost is exempt — it's
        // a secure context for installability).
        if pwa_assets.is_some() && !forwarded_https(&peek_str) && !peer_addr.ip().is_loopback() {
            static PWA_TLS_WARNED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !PWA_TLS_WARNED.swap(true, Ordering::Relaxed) {
                eprintln!(
                    "[pwa] reachable over plain HTTP from a non-loopback client — installs \
                     require HTTPS. Terminate TLS at a proxy and forward 'X-Forwarded-Proto: https'."
                );
            }
        }
        // Mark the session cookie `Secure` when the client-facing connection is
        // HTTPS (auto-detected from the proxy's X-Forwarded-Proto), or when the
        // config forces it on. Off for plain-HTTP dev so the cookie isn't dropped.
        let secure_cookie = config.secure_cookies || forwarded_https(&peek_str);
        // Rendered here, past the auth gates above: the static paint (and the shared
        // state in it) reaches exactly the visitors the live page would.
        let target = request_line(&peek_str).1;
        let Some((status, page, gzip)) = capsule.for_mode(initial_theme.as_deref()).render(
            root.as_ref(),
            &shared,
            target,
            route_handler.is_some(),
            crate::compress::accepts_gzip(&peek_str),
        ) else {
            let _ = capsule::serve_not_found(stream).await;
            return;
        };
        if let Err(e) = capsule::serve_page(
            stream,
            status,
            &page,
            gzip,
            Some(&session_id),
            is_new_session,
            secure_cookie,
        )
        .await
        {
            eprintln!("[{}] Failed to serve capsule: {}", peer_addr, e);
        }
    } else {
        eprintln!("[{}] Unknown request type", peer_addr);
    }
}

/// What a routed view reads, from [`ConnectionState::view_state_keys`].
struct ViewStates {
    /// `(type, cache key)` of every shared/persisted state the view reads.
    keys: Vec<(TypeId, String)>,
    /// A default for every state type the view reads that the connection lacked.
    defaults: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
}

/// Per-connection state container supporting multiple state types.
struct ConnectionState {
    /// Unique connection ID for this connection.
    connection_id: u64,
    /// Session ID for this connection (used for persisted state keying).
    session_id: String,
    /// State values keyed by TypeId, supporting multiple state types per connection.
    /// Note: For persisted state, the authoritative copy is in SharedServerState.
    states: HashMap<TypeId, Box<dyn Any + Send + Sync>>,
    /// Registered event handlers, keyed by stable handler id (grows only with
    /// distinct handlers; reset to the full set on each full render).
    handlers: HashMap<u32, HandlerFn>,
    /// Synced elements that need to re-render on state change.
    synced_elements: Vec<SyncedElement>,
    /// Symbols that have been sent to this client (for incremental symbol updates).
    /// Maps symbol string -> symbol index (0x80+). Uses u32 for varint encoding.
    sent_symbols: HashMap<String, u32>,
    /// Keys this connection is subscribed to (for cleanup on disconnect).
    subscribed_keys: HashSet<String>,
    /// Content hashes of last-sent synced element renders (for render dedup).
    /// Maps synced element ID -> content hash. If identical, skip re-emission.
    synced_hashes: HashMap<u32, u64>,
    /// Class-referenced CSS rules already delivered to this client (lazy CSS).
    /// Each rule is sent once via `STYLE_DEF` the first time it is referenced.
    sent_css: HashSet<crate::style_tokens::StyleKey>,
    /// `(category, code)` name-map entries already delivered to this client (lazy names).
    /// Each is sent once via `MAP_DEF` the first time its code is referenced.
    sent_maps: HashSet<(u8, u8)>,
    /// Target/selector slot indices assigned during the initial render. Synced
    /// updates reuse these to re-bind regenerated elements to the client-side
    /// action state set up by the initial DOM's INIT_TARGET/INIT_SELECTOR opcodes.
    client_actions: ClientActionIndices,
    /// Token-bucket allowance for inbound events (rate limiting). Refilled lazily
    /// based on elapsed time; each processed event/route message consumes one token.
    event_tokens: f64,
    /// When `event_tokens` was last refilled.
    last_event_refill: Instant,
    /// Who the connection belongs to, under delegated auth (set at the handshake).
    identity: Option<crate::delegated_auth::Identity>,
}

impl ConnectionState {
    fn new(connection_id: u64, session_id: SessionId) -> Self {
        Self {
            connection_id,
            session_id: session_id.as_str().to_string(),
            states: HashMap::new(),
            handlers: HashMap::new(),
            synced_elements: Vec::new(),
            sent_symbols: HashMap::new(),
            subscribed_keys: HashSet::new(),
            synced_hashes: HashMap::new(),
            sent_css: HashSet::new(),
            sent_maps: HashSet::new(),
            client_actions: ClientActionIndices::default(),
            // Start with a full bucket so a fresh connection can burst.
            event_tokens: EVENT_BUCKET_CAPACITY,
            last_event_refill: Instant::now(),
            identity: None,
        }
    }

    /// Token-bucket rate limit for inbound client messages.
    ///
    /// Returns true if the message is within budget (and consumes a token), false
    /// if it should be dropped. Refills `EVENT_REFILL_PER_SEC` tokens/second up to
    /// `EVENT_BUCKET_CAPACITY`, allowing brief human-speed bursts while capping a
    /// flood of well-formed events (each of which would otherwise run a handler,
    /// re-render synced regions, and possibly broadcast to every connection).
    fn allow_event(&mut self) -> bool {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_event_refill).as_secs_f64();
        self.last_event_refill = now;
        self.event_tokens =
            (self.event_tokens + elapsed * EVENT_REFILL_PER_SEC).min(EVENT_BUCKET_CAPACITY);
        if self.event_tokens >= 1.0 {
            self.event_tokens -= 1.0;
            true
        } else {
            false
        }
    }

    /// Build a synced-update message for `changed_type` after `changes`,
    /// optionally injecting the authoritative shared/persisted copy keyed by
    /// `inject_key` (read from the shared cache). The broadcast path and the
    /// post-handler render paths differ only in that key, so they share this.
    fn build_type_update(
        &mut self,
        shared: &SharedServerState,
        changed_type: TypeId,
        changes: ChangeSet,
        inject_key: Option<&str>,
    ) -> Result<Bytes, Box<dyn Error + Send + Sync>> {
        // `states` only holds defaults for shared/persisted state; inject the
        // authoritative copies so any region re-rendered here (including nested
        // regions over shared state inside a memory region) paints real data.
        let cache_guard = shared
            .shared_cache
            .read()
            .map_err(|_| "shared cache lock poisoned")?;
        // Floor new nested ids above every id this client holds, so a region minted by
        // this update can never collide with (and be morph-preserved as) a live span.
        let synced_id_floor = self
            .synced_elements
            .iter()
            .map(|se| se.id + 1)
            .max()
            .unwrap_or(0);
        let mut discovered: Vec<crate::builder::SyncedElement> = Vec::new();
        let mut rerendered: Vec<u32> = Vec::new();
        let update = {
            let mut states_map: HashMap<TypeId, &(dyn Any + Send + Sync)> =
                self.states.iter().map(|(k, v)| (*k, v.as_ref())).collect();
            for (tid, key) in
                shared_persisted_keys(&self.handlers, &self.synced_elements, &self.session_id)
            {
                if let Some(state) = cache_guard.get(&key) {
                    states_map.insert(tid, state.as_ref());
                }
            }
            if let Some(state) = inject_key.and_then(|key| cache_guard.get(key)) {
                states_map.insert(changed_type, state.as_ref());
            }
            build_synced_update_with_known_symbols(
                &self.synced_elements,
                &states_map,
                &mut self.handlers,
                changes,
                Some(&mut self.sent_symbols),
                Some(changed_type),
                Some(&mut self.synced_hashes),
                Some(&mut self.sent_css),
                Some(&mut self.sent_maps),
                Some(&mut discovered),
                Some(&mut rerendered),
                synced_id_floor,
                Some(&mut self.client_actions),
            )
        };
        drop(cache_guard);
        // A re-rendered region may have changed its set of nested regions: register the
        // new ones, drop the ones that no longer exist, and subscribe any shared state the
        // newcomers read. The kept ones adopt their parent's fresh renderer even when
        // nothing re-rendered (a closure region's renderer changes with its parent).
        // reconcile_nested_regions is the single owner of secondary-read
        // cache/subscription creation: it runs on this path AND on the route-swap
        // path, and after registering the discovered regions it caches/subscribes
        // every shared/persisted read of every registered region and handler.
        self.reconcile_nested_regions(shared, discovered, &rerendered)?;
        Ok(update)
    }

    /// Reconcile nested-region registrations after an update pass: `discovered` is every
    /// nested region encountered while re-rendering (kept + new), `rerendered` the regions
    /// that re-rendered. A registered region whose parent re-rendered without re-discovering
    /// it is gone from the client DOM — unregister it (and, transitively, its own children)
    /// so no later broadcast re-renders a stale span. Kept regions get their freshly-built
    /// renderer (its closures may capture newer content); new ones are registered.
    ///
    /// Every read of every discovered region is seeded, not just the primary one: memory
    /// reads land in the connection's state map, shared/persisted reads get a cache entry
    /// (both `__shared__:` and `{table}:{session}` keys) plus a subscription. This is the
    /// single owner of that cache/subscription work — the update pass and the route swap
    /// both call this function.
    fn reconcile_nested_regions(
        &mut self,
        shared: &SharedServerState,
        discovered: Vec<crate::builder::SyncedElement>,
        rerendered: &[u32],
    ) -> Result<(), Box<dyn Error + Send + Sync>> {
        // A pass that discovered no region and re-rendered none leaves the region set
        // as it was: nothing to drop, register, seed or subscribe. Return before taking
        // the process-wide shared-cache write lock, which every connection's update
        // pass would otherwise contend on even when nothing changed.
        if discovered.is_empty() && rerendered.is_empty() {
            return Ok(());
        }
        let discovered_ids: std::collections::HashSet<u32> =
            discovered.iter().map(|d| d.id).collect();
        let rerendered_set: std::collections::HashSet<u32> = rerendered.iter().copied().collect();
        let mut dropped: std::collections::HashSet<u32> = std::collections::HashSet::new();
        loop {
            let mut changed = false;
            for se in &self.synced_elements {
                let Some(parent) = se.parent else { continue };
                if dropped.contains(&se.id) {
                    continue;
                }
                let orphaned = dropped.contains(&parent);
                let stale = rerendered_set.contains(&parent) && !discovered_ids.contains(&se.id);
                if orphaned || stale {
                    dropped.insert(se.id);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        if !dropped.is_empty() {
            self.synced_elements.retain(|se| !dropped.contains(&se.id));
            self.synced_hashes.retain(|id, _| !dropped.contains(id));
        }
        for region in discovered {
            // A region first discovered during an update pass can read states the
            // connection never seeded (states are seeded at first render and on view
            // swap only): seed EVERY read — not just the region's primary type — via
            // that read's own default_state_for, so later update passes and handlers
            // on that type find the connection's copy.
            //
            // Growth bound: `states` gains at most one entry per distinct state
            // TYPE the connection ever renders (the seeding is idempotent per
            // TypeId), so region churn — a region disappearing and a same-typed one
            // reappearing — never grows it. The bound is the app's number of state
            // types, a compile-time constant, not client-controlled input. Entries
            // are deliberately kept when their region disappears: a handler on that
            // type bound elsewhere, or a later re-discovery, reuses the connection's
            // copy instead of minting a fresh default (see the token-stability test
            // in tests/nested_regions_update.rs). Disconnect drops the whole map.
            for read in region.reads() {
                if let std::collections::hash_map::Entry::Vacant(slot) =
                    self.states.entry(read.type_id)
                {
                    if let Some(default) = region.create_default_state_for(read.type_id) {
                        slot.insert(default);
                    }
                }
            }
            if let Some(existing) = self
                .synced_elements
                .iter_mut()
                .find(|se| se.id == region.id)
            {
                *existing = region;
            } else {
                self.synced_elements.push(region);
            }
        }
        // Single owner of shared/persisted cache + subscription creation: every
        // update pass and every route swap go through this function, so there is
        // no second copy elsewhere. A shared/persisted read of a region discovered
        // mid-pass — a multi-state region's secondary reads included — may have no
        // cache entry yet (entries are created lazily at connect, and only for
        // "__shared__:" keys): create it now for EVERY read of every registered
        // region and handler, via that read's own default_state_for, covering
        // persisted "{table}:{session}" keys as well, so the next pass injects the
        // real copy, and subscribe the connection to its broadcasts.
        //
        // Growth bound: `subscribed_keys` gains at most one entry per shared /
        // persisted TABLE the connection ever reads — one key per table, not
        // per region or per pass — so it is bounded by the app's table count, a
        // compile-time constant, and region churn never grows it. Keys are kept
        // when their region disappears so a re-discovered region (or a handler
        // on that table, which re-subscribes on dispatch) keeps receiving
        // broadcasts; disconnect removes them all (unregister_connection).
        let keys = shared_persisted_keys(&self.handlers, &self.synced_elements, &self.session_id);
        if !keys.is_empty() {
            let mut cache = shared
                .shared_cache
                .write()
                .map_err(|_| "shared cache lock poisoned")?;
            for (tid, key) in keys {
                if let std::collections::hash_map::Entry::Vacant(slot) = cache.entry(key.clone()) {
                    if let Some(synced) = self
                        .synced_elements
                        .iter()
                        .find(|s| s.reads().iter().any(|read| read.type_id == tid))
                    {
                        if let Some(default) = synced.create_default_state_for(tid) {
                            slot.insert(default);
                        }
                    }
                }
                if self.subscribed_keys.insert(key.clone()) {
                    shared.subscribe(self.connection_id, &key);
                }
            }
        }
        Ok(())
    }

    /// Run `handler` against its state. Shared/persisted state executes on (and is
    /// written back to) the shared cache, is marked dirty if persisted, broadcast to
    /// other subscribers, and subscribed to; memory state executes on the connection.
    /// Returns the cache key (Some for shared/persisted) so the caller can render
    /// from the copy the handler just wrote.
    fn dispatch_handler(
        &mut self,
        shared: &SharedServerState,
        handler: &HandlerFn,
        ctx: &EventContext,
    ) -> Result<Option<String>, Box<dyn Error + Send + Sync>> {
        let state_type_id = handler.state_type_id();
        let cache_key = shared_cache_key(
            handler.storage_type(),
            handler.table_name(),
            &self.session_id,
        );
        if let Some(key) = &cache_key {
            // Shared/persisted: execute on the shared cache, then write-back side effects.
            let mut cache = shared
                .shared_cache
                .write()
                .map_err(|_| "shared cache lock poisoned")?;
            let state = cache
                .entry(key.clone())
                .or_insert_with(|| handler.create_state());
            handler.call_with_context(state.as_mut(), ctx);
            drop(cache);

            if handler.storage_type() == StorageType::Persisted {
                shared.mark_dirty(key);
            }
            shared.broadcast(key, state_type_id, handler.changes(), self.connection_id);
            if self.subscribed_keys.insert(key.clone()) {
                shared.subscribe(self.connection_id, key);
            }
        } else {
            // Memory state: connection-local.
            self.ensure_state_initialized_for(handler);
            if let Some(state) = self.get_state_mut(state_type_id) {
                handler.call_with_context(state, ctx);
            }
        }
        Ok(cache_key)
    }

    /// Apply a route change — a client `R<path>` message or a server-initiated
    /// navigation: swap the built-in router's view and/or run the app's `on_route`
    /// handler. Returns the update messages to send, in order.
    fn apply_route(
        &mut self,
        shared: &SharedServerState,
        route_handler: Option<&HandlerFn>,
        path: &str,
    ) -> Result<Vec<Bytes>, Box<dyn Error + Send + Sync>> {
        let mut out = Vec::new();
        // Built-in router: update CurrentRoute so the outlet re-renders the matched
        // view, then reconcile the view's renderer registrations so its stateful
        // regions stay live (and the prior view's are pruned).
        // The runtime reports its path on every open (including `/`), so a returning
        // session whose state still points at a previous page lands on the URL it
        // actually loaded; when nothing changed, the swap is skipped.
        if let Some(router) = crate::router::installed_router() {
            let same = self
                .get_state_mut(TypeId::of::<crate::router::CurrentRoute>())
                .and_then(|s| s.downcast_ref::<crate::router::CurrentRoute>())
                .is_some_and(|r| r.path() == path);
            if !same {
                let update = self.render_route_view_swap(shared, router, path)?;
                if !update.is_empty() {
                    out.push(update);
                }
            }
        }
        if let Some(handler) = route_handler {
            let ctx = EventContext::from_text(path)
                .with_session(self.session_id.clone())
                .with_identity(self.identity.clone());
            let state_type_id = handler.state_type_id();
            if crate::router::installed_router().is_some() {
                // A router owns the route view + nav re-render (above). Run the app's
                // on_route purely for side-effects on the connection's state — no
                // shared write, no broadcast, no re-render: re-rendering shared
                // renderers here would fight the router's view swap.
                self.ensure_state_initialized_for(handler);
                if let Some(state) = self.get_state_mut(state_type_id) {
                    handler.call_with_context(state, &ctx);
                }
            } else {
                // No router: dispatch like a regular event handler — shared/persisted
                // executes on the shared cache (broadcast + subscribed), memory state
                // on the connection.
                let cache_key = self.dispatch_handler(shared, handler, &ctx)?;
                let update = self.build_type_update(
                    shared,
                    state_type_id,
                    handler.changes(),
                    cache_key.as_deref(),
                )?;
                if !update.is_empty() {
                    out.push(update);
                }
            }
        }
        Ok(out)
    }

    /// Swap the built-in router's outlet to `path`: update `CurrentRoute`, seed the
    /// matched view's renderer states, prune the previous view's regions, render the
    /// new view (ids floored above any still on the client), then register the new
    /// regions and subscribe any shared/persisted state they read. Returns the update
    /// bytes for the caller to send.
    fn render_route_view_swap(
        &mut self,
        shared: &SharedServerState,
        router: &crate::router::Router,
        path: &str,
    ) -> Result<Bytes, Box<dyn Error + Send + Sync>> {
        let route_tid = TypeId::of::<crate::router::CurrentRoute>();
        self.states
            .entry(route_tid)
            .or_insert_with(|| Box::new(crate::router::CurrentRoute::default()));
        if let Some(route) = self
            .get_state_mut(route_tid)
            .and_then(|s| s.downcast_mut::<crate::router::CurrentRoute>())
        {
            route.set_path(path);
        }

        // Initialize any state the matched view's renderers read, so the outlet can
        // render them inline. `or_insert` preserves state from a prior visit. A
        // region reading several states seeds every one of its reads.
        let view = router.build_for_path(path);
        for r in crate::builder::extract_renderers(&view) {
            for read in r.reads() {
                if let Some(default) = r.default_state_for(read.type_id) {
                    self.states.entry(read.type_id).or_insert(default);
                }
            }
        }

        // Drop the render-hash dedup cache across a view swap: hashes exist only to skip
        // re-sending unchanged content, and after a swap the client's DOM for any reused
        // region id is not guaranteed to match what the hash claims was last sent (a lost
        // or partially-applied update would otherwise be pinned stale forever).
        self.synced_hashes.clear();

        // Prune the previous view's regions (every synced region descended from a
        // region reading CurrentRoute) so the new view's regions render fresh,
        // not against stale ids.
        let route_regions: HashSet<u32> = self
            .synced_elements
            .iter()
            .filter(|se| se.reads().iter().any(|read| read.type_id == route_tid))
            .map(|se| se.id)
            .collect();
        let mut stale = HashSet::new();
        let mut frontier: Vec<u32> = route_regions.iter().copied().collect();
        while !frontier.is_empty() {
            let next: Vec<u32> = self
                .synced_elements
                .iter()
                .filter(|se| {
                    se.parent.is_some_and(|p| frontier.contains(&p)) && !stale.contains(&se.id)
                })
                .map(|se| se.id)
                .collect();
            for id in &next {
                stale.insert(*id);
            }
            frontier = next;
        }
        // Floor new ids above every id currently on the client (including the view
        // being pruned), so a swapped-in region never reuses a just-removed id (which
        // the client morph would preserve as a stale span). Computed before the retain.
        let synced_id_floor = self
            .synced_elements
            .iter()
            .map(|se| se.id)
            .max()
            .map(|m| m + 1)
            .unwrap_or(0);
        self.synced_elements.retain(|se| !stale.contains(&se.id));

        let mut discovered: Vec<crate::builder::SyncedElement> = Vec::new();
        let mut rerendered: Vec<u32> = Vec::new();
        let update = {
            // `states` only holds defaults for shared state; the authoritative copy is
            // in the shared cache. Override before rendering so the swapped-in view
            // doesn't paint from empty defaults. The page's known regions are not
            // enough: the new view's regions (nested ones included) are registered
            // only after this render, so look them up in the view itself.
            let cache_guard = shared
                .shared_cache
                .read()
                .map_err(|_| "shared cache lock poisoned")?;
            let ViewStates {
                keys: view_keys,
                defaults: view_defaults,
            } = self.view_state_keys(&cache_guard, &view);
            // A nested region renders nothing without a state: seed the default of
            // every type the view reads (memory state, and shared state nobody has
            // published yet). `or_insert` keeps the state of a prior visit.
            for (tid, state) in view_defaults {
                self.states.entry(tid).or_insert(state);
            }
            let mut states_map: HashMap<TypeId, &(dyn Any + Send + Sync)> =
                self.states.iter().map(|(k, v)| (*k, v.as_ref())).collect();
            for (tid, key) in
                shared_persisted_keys(&self.handlers, &self.synced_elements, &self.session_id)
                    .into_iter()
                    .chain(view_keys)
            {
                if let Some(state) = cache_guard.get(&key) {
                    states_map.insert(tid, state.as_ref());
                }
            }
            build_synced_update_with_known_symbols(
                &self.synced_elements,
                &states_map,
                &mut self.handlers,
                ChangeSet::all(),
                Some(&mut self.sent_symbols),
                Some(route_tid),
                Some(&mut self.synced_hashes),
                Some(&mut self.sent_css),
                Some(&mut self.sent_maps),
                Some(&mut discovered),
                Some(&mut rerendered),
                synced_id_floor,
                Some(&mut self.client_actions),
            )
        };

        // Register the new view's regions (refreshing kept ones), drop any the swap
        // re-rendered away, and seed/cache/subscribe every read they have.
        self.reconcile_nested_regions(shared, discovered, &rerendered)?;
        for (_, key) in
            shared_persisted_keys(&self.handlers, &self.synced_elements, &self.session_id)
        {
            if self.subscribed_keys.insert(key.clone()) {
                shared.subscribe(self.connection_id, &key);
            }
        }
        Ok(update)
    }

    /// Every shared/persisted state `view` reads, as `(type, cache key)`, nested regions
    /// included, and a default for each state type it reads that the connection
    /// doesn't hold yet. Found like the connection's opening pass finds the page's regions:
    /// render the view, collect its regions, and repeat with the states found until no
    /// new type appears. Each pass renders with the cached copies found so far, so a
    /// region that only exists for the real data (not the empty default) counts too.
    fn view_state_keys(
        &self,
        cache: &HashMap<String, Box<dyn Any + Send + Sync>>,
        view: &ElementBuilder,
    ) -> ViewStates {
        let mut defaults: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
        let mut keys: Vec<(TypeId, String)> = Vec::new();
        loop {
            let (new_types, found) = {
                let mut states: HashMap<TypeId, &(dyn Any + Send + Sync)> =
                    self.states.iter().map(|(k, v)| (*k, v.as_ref())).collect();
                for (tid, state) in &defaults {
                    states.entry(*tid).or_insert(state.as_ref());
                }
                for (tid, key) in &keys {
                    if let Some(state) = cache.get(key) {
                        states.insert(*tid, state.as_ref());
                    }
                }
                let mut ctx = BuildContext::new();
                if states.is_empty() {
                    let placeholder: () = ();
                    ctx.collect_symbols(view, &placeholder);
                    ctx.emit(view, &placeholder);
                } else {
                    ctx.collect_symbols_multi(view, &states);
                    ctx.emit_multi(view);
                }
                let synced = ctx.take_synced_elements();
                let found = shared_persisted_keys(ctx.handlers(), &synced, &self.session_id);
                // A default for every read type of every region the view has, so a
                // multi-state region renders here too (the single-state case is the
                // region's one read, as before).
                let mut new_types: Vec<(TypeId, Box<dyn Any + Send + Sync>)> = Vec::new();
                for se in &synced {
                    for read in se.reads() {
                        if !states.contains_key(&read.type_id)
                            && !new_types.iter().any(|(tid, _)| *tid == read.type_id)
                        {
                            if let Some(default) = se.create_default_state_for(read.type_id) {
                                new_types.push((read.type_id, default));
                            }
                        }
                    }
                }
                (new_types, found)
            };
            let mut grew = false;
            for (tid, state) in new_types {
                if let std::collections::hash_map::Entry::Vacant(slot) = defaults.entry(tid) {
                    slot.insert(state);
                    grew = true;
                }
            }
            for key in found {
                if !keys.contains(&key) {
                    keys.push(key);
                    grew = true;
                }
            }
            if !grew {
                return ViewStates { keys, defaults };
            }
        }
    }

    /// Render the full initial DOM for this connection: render every region with the
    /// authoritative state (memory from the connection, shared/persisted from the
    /// cache), reusing the startup composite table so composite ids match the capsule
    /// CSS, then capture handlers/synced/symbols/client-actions and prepend lazy CSS.
    fn render_initial_dom(
        &mut self,
        shared: &SharedServerState,
        root_element: &ElementBuilder,
        composite_table: &crate::style_groups::CompositeTable,
    ) -> Result<Bytes, Box<dyn Error + Send + Sync>> {
        let mut ctx = BuildContext::new();

        let cache_guard = shared
            .shared_cache
            .read()
            .map_err(|_| "shared cache lock poisoned")?;
        let mut states_map: HashMap<TypeId, &(dyn Any + Send + Sync)> =
            self.states.iter().map(|(k, v)| (*k, v.as_ref())).collect();
        // Override memory defaults with the shared/persisted instances from the cache.
        for (tid, key) in
            shared_persisted_keys(&self.handlers, &self.synced_elements, &self.session_id)
        {
            if let Some(state) = cache_guard.get(&key) {
                states_map.insert(tid, state.as_ref());
            }
        }

        // Reuse the startup composite table so composite ids match the CSS baked into
        // the capsule (re-analyzing different DOM state would reassign ids).
        ctx.set_composite_table(composite_table.clone());
        if states_map.is_empty() {
            let placeholder: () = ();
            ctx.collect_symbols(root_element, &placeholder);
            ctx.emit(root_element, &placeholder);
        } else {
            ctx.collect_symbols_multi(root_element, &states_map);
            ctx.emit_multi(root_element);
        }
        drop(cache_guard);

        self.handlers = ctx.handlers().clone();
        self.synced_elements = ctx.take_synced_elements();
        self.synced_hashes = ctx.take_synced_hashes();
        self.sent_symbols = ctx.take_symbol_map();
        self.client_actions = ctx.client_action_indices();
        // Prepend STYLE_DEF for the styles this render uses (lazy CSS): the capsule
        // ships only global CSS; class rules arrive over the wire.
        Ok(ctx.finish_with_style_defs(&mut self.sent_css, &mut self.sent_maps))
    }

    /// Ensure state of a given type is initialized using the handler's factory.
    fn ensure_state_initialized_for(&mut self, handler: &HandlerFn) {
        let type_id = handler.state_type_id();
        self.states
            .entry(type_id)
            .or_insert_with(|| handler.create_state());
    }

    /// Initialize all states from the registered handlers and synced elements.
    fn initialize_all_states(&mut self) {
        // Collect unique state types from handlers
        let handlers: Vec<HandlerFn> = self.handlers.values().cloned().collect();
        for handler in &handlers {
            self.ensure_state_initialized_for(handler);
        }
        // Also initialize states from synced element renderers
        // These states might not have handlers but need to exist for rendering.
        // A region reading several states seeds every one of its reads.
        for synced in &self.synced_elements {
            for read in synced.reads() {
                if let Some(default) = synced.create_default_state_for(read.type_id) {
                    self.states.entry(read.type_id).or_insert(default);
                }
            }
        }
    }

    /// Get mutable state by TypeId for type-erased access.
    fn get_state_mut(&mut self, type_id: TypeId) -> Option<&mut (dyn Any + Send + Sync)> {
        self.states.get_mut(&type_id).map(|s| s.as_mut())
    }

    /// Take all states out of this connection (for caching on disconnect).
    fn take_states(&mut self) -> HashMap<TypeId, Box<dyn Any + Send + Sync>> {
        std::mem::take(&mut self.states)
    }

    /// Restore states from a cached session.
    fn restore_states(&mut self, cached: HashMap<TypeId, Box<dyn Any + Send + Sync>>) {
        self.states = cached;
    }

    /// Initialize missing states (fill gaps for types not in the cache).
    fn initialize_missing_states(&mut self) {
        let handlers: Vec<HandlerFn> = self.handlers.values().cloned().collect();
        for handler in &handlers {
            let type_id = handler.state_type_id();
            self.states
                .entry(type_id)
                .or_insert_with(|| handler.create_state());
        }
        for synced in &self.synced_elements {
            for read in synced.reads() {
                if let Some(default) = synced.create_default_state_for(read.type_id) {
                    self.states.entry(read.type_id).or_insert(default);
                }
            }
        }
    }
}

/// RAII guard that unregisters a connection when dropped.
///
/// Ensures cleanup happens even if `handle_websocket` panics.
struct ConnectionGuard {
    shared: Arc<SharedServerState>,
    connection_id: u64,
    session: String,
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.shared.unregister_connection(self.connection_id);
        // Its extension sockets close, its tickets are refused.
        self.shared.tickets.close_page(self.connection_id);
        // GC this session's action entries so the registry stays bounded by live sessions.
        self.shared.drop_action_session(&self.session);
    }
}

/// Per-connection context for [`handle_websocket`]: the app root and shared state
/// plus the resolved appearance/routing config, cloned per connection in `run()`.
struct ConnContext<F> {
    root: Arc<F>,
    shared: Arc<SharedServerState>,
    session_id: SessionId,
    route_handler: Option<Arc<HandlerFn>>,
    initial_theme: Option<Arc<crate::theme::Theme>>,
    composite_table: Arc<crate::style_groups::CompositeTable>,
    metrics: Arc<Metrics>,
    /// Identity established by delegated auth at the handshake.
    identity: Option<crate::delegated_auth::Identity>,
    /// Delegated auth and the handshake head, to re-validate the open connection.
    revalidate: Option<(Arc<crate::delegated_auth::DelegatedAuth>, String)>,
    /// `ServerConfig::idle_timeout`: how long an unresponsive peer is kept.
    idle_timeout: Duration,
}

/// Dead-peer detection (`ServerConfig::idle_timeout`). After half the idle
/// timeout without a message from the peer the server pings; a peer still
/// silent half a timeout later is closed. Browsers answer Pings on their own,
/// so a live tab is never closed however idle its user. Only messages from the
/// peer count: what the server sends proves nothing about the peer.
#[derive(Debug)]
struct Heartbeat {
    interval: Duration,
    quiet_since: Instant,
    awaiting_pong: bool,
}

/// What the heartbeat asks for once its interval has run out.
#[derive(Debug, PartialEq, Eq)]
enum Beat {
    Ping,
    Close,
}

impl Heartbeat {
    fn new(idle_timeout: Duration, now: Instant) -> Self {
        Self {
            interval: idle_timeout.max(crate::config::MIN_IDLE_TIMEOUT) / 2,
            quiet_since: now,
            awaiting_pong: false,
        }
    }

    /// The peer sent something: it is alive.
    fn heard(&mut self, now: Instant) {
        self.quiet_since = now;
        self.awaiting_pong = false;
    }

    /// How long until [`Self::due`] has something to do.
    fn wait(&self, now: Instant) -> Duration {
        self.interval
            .saturating_sub(now.saturating_duration_since(self.quiet_since))
    }

    /// `None` before the interval has run out; then a Ping, or Close if the
    /// last Ping went unanswered.
    fn due(&mut self, now: Instant) -> Option<Beat> {
        if now.saturating_duration_since(self.quiet_since) < self.interval {
            return None;
        }
        self.quiet_since = now;
        if self.awaiting_pong {
            return Some(Beat::Close);
        }
        self.awaiting_pong = true;
        Some(Beat::Ping)
    }
}

/// How long a new connection waits for the runtime's `R<path>` before
/// rendering `/` (the runtime sends it on open, so it normally arrives within a
/// round trip; a client that never sends it only delays its first frame).
const FIRST_ROUTE_WAIT: Duration = Duration::from_millis(500);

/// The built-in router's state at `path`.
fn route_at(path: &str) -> crate::router::CurrentRoute {
    let mut route = crate::router::CurrentRoute::default();
    route.set_path(path);
    route
}

async fn handle_websocket<F>(
    ws_stream: tokio_tungstenite::WebSocketStream<TcpStream>,
    peer_addr: SocketAddr,
    cx: ConnContext<F>,
) -> Result<(), Box<dyn Error + Send + Sync>>
where
    F: Fn() -> ElementBuilder + Send + Sync + 'static,
{
    let ConnContext {
        root,
        shared,
        session_id,
        route_handler,
        initial_theme,
        composite_table,
        metrics,
        identity,
        revalidate,
        idle_timeout,
    } = cx;
    let (mut write, mut read) = ws_stream.split();

    // With the built-in router, wait briefly for the path the runtime reports as
    // soon as the socket opens (`R<path>`), so the initial DOM already renders the
    // requested route. Rendering `/` first and swapping on that message would
    // flash the `/` view on every deep link (and replace an SSR paint of the
    // right route with it). The message is still handled below, like any other:
    // the route swap is a no-op by then, and `on_route` runs.
    let mut early = None;
    let mut initial_path = None;
    if crate::router::installed_router().is_some() {
        if let Ok(Some(item)) = timeout(FIRST_ROUTE_WAIT, read.next()).await {
            if let Ok(Message::Text(text)) = &item {
                initial_path = text.strip_prefix('R').map(str::to_string);
            }
            early = Some(item);
        }
    }
    let mut read = futures::stream::iter(early).chain(read);

    // Allocate connection ID and register broadcast channel. The receiver is
    // consumed in the main loop so background state changes (and cross-tab
    // persisted updates) re-render and push diffs without a client event.
    let connection_id = shared.next_connection_id();
    let (broadcast_tx, broadcast_rx) =
        async_channel::bounded::<BroadcastMsg>(shared.broadcast_capacity);
    shared.register_connection(connection_id, broadcast_tx);

    // RAII guard ensures cleanup on drop (even on panic)
    let _cleanup = ConnectionGuard {
        shared: Arc::clone(&shared),
        connection_id,
        session: session_id.as_str().to_string(),
    };

    // Create per-connection state with the session ID from cookie
    crate::ext_socket::enter(
        crate::ext_socket::ConnectionInfo {
            connection_id,
            session: session_id.as_str().to_string(),
            identity: identity.clone(),
        },
        Arc::clone(&shared),
    );
    let mut conn_state = ConnectionState::new(connection_id, session_id);
    conn_state.identity = identity;

    // Build the root element, wrapping with theme synced region if theme is configured.
    // Theme synced builder must be a sibling of the root (not a child), because
    // synced elements clear their children on re-render — a child synced element
    // would be destroyed when the parent re-renders.
    let root_element = if initial_theme.is_some() {
        use crate::builder::el;
        use crate::protocol::El;
        use crate::theme::theme_synced_builder;
        el(El::Div).append([root(), theme_synced_builder()])
    } else {
        root()
    };

    // Discovery pass: find every handler and synced region. Regions are rendered
    // with default states so that regions nested inside another renderer's output
    // (and the handlers they bind) are discovered too; iterate until no new state
    // type appears.
    let mut discovered: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
    if let Some(path) = &initial_path {
        // Discover the requested route's view, not `/`'s.
        discovered.insert(
            TypeId::of::<crate::router::CurrentRoute>(),
            Box::new(route_at(path)),
        );
    }
    loop {
        let mut ctx = BuildContext::new();
        if discovered.is_empty() {
            let placeholder: () = ();
            ctx.collect_symbols(&root_element, &placeholder);
            ctx.emit(&root_element, &placeholder);
        } else {
            let refs: HashMap<TypeId, &(dyn Any + Send + Sync)> =
                discovered.iter().map(|(k, v)| (*k, v.as_ref())).collect();
            ctx.collect_symbols_multi(&root_element, &refs);
            ctx.emit_multi(&root_element);
        }
        conn_state.handlers = ctx.handlers().clone();
        conn_state.synced_elements = ctx.take_synced_elements();
        let before = discovered.len();
        // A default for EACH read type of EVERY region: a region reading several
        // states needs them all present to render (and to expose its own nested
        // regions), so an unseen second type is seeded here too.
        for synced in &conn_state.synced_elements {
            for read in synced.reads() {
                if let Some(default) = synced.create_default_state_for(read.type_id) {
                    discovered.entry(read.type_id).or_insert(default);
                }
            }
        }
        if discovered.len() == before {
            break;
        }
    }

    // Pre-populate theme state with initial value (before state initialization)
    if let Some(ref theme) = initial_theme {
        use crate::theme::Theme;
        conn_state
            .states
            .insert(TypeId::of::<Theme>(), Box::new(theme.as_ref().clone()));
    }

    // Seed the built-in CurrentRoute so the outlet renders the path the client
    // reported, or `/` if it didn't in time (its R<path> then swaps the view).
    if crate::router::installed_router().is_some() {
        conn_state.states.insert(
            TypeId::of::<crate::router::CurrentRoute>(),
            Box::new(route_at(initial_path.as_deref().unwrap_or("/"))),
        );
    }

    // Restore cached session state if available, otherwise initialize fresh
    if let Some(cached) = shared.restore_session(conn_state.session_id.as_str()) {
        println!("[{}] Restored cached session state", peer_addr);
        conn_state.restore_states(cached);
        conn_state.initialize_missing_states();
    } else {
        conn_state.initialize_all_states();
    }
    // A restored session's route is the page it left; the reported path wins.
    if let Some(path) = &initial_path {
        conn_state.states.insert(
            TypeId::of::<crate::router::CurrentRoute>(),
            Box::new(route_at(path)),
        );
    }

    // Subscribe to every shared/persisted state this connection renders or
    // mutates, so broadcasts (cross-tab persisted writes, or background
    // `update_shared` calls) re-render it. Also lazily create the single shared
    // instance so the first connection doesn't render an empty default.
    {
        let keys = shared_persisted_keys(
            &conn_state.handlers,
            &conn_state.synced_elements,
            &conn_state.session_id,
        );
        let mut cache = shared
            .shared_cache
            .write()
            .map_err(|_| "shared cache lock poisoned")?;
        for (tid, key) in keys {
            if key.starts_with("__shared__:") {
                // Lazily create the shared instance from any region that reads it
                // (a multi-state region contributes every one of its shared reads).
                if let Some(synced) = conn_state
                    .synced_elements
                    .iter()
                    .find(|s| s.reads().iter().any(|read| read.type_id == tid))
                {
                    if let Some(default) = synced.create_default_state_for(tid) {
                        cache.entry(key.clone()).or_insert(default);
                    }
                }
            }
            if conn_state.subscribed_keys.insert(key.clone()) {
                shared.subscribe(conn_state.connection_id, &key);
            }
        }
    }

    // Now rebuild the DOM with all states available
    // Build a HashMap of all states for multi-state rendering
    // For persisted state, use shared cache; for memory state, use connection state
    let initial_dom = conn_state.render_initial_dom(&shared, &root_element, &composite_table)?;

    // Send initial DOM message (global CSS is in the capsule; class rules are
    // delivered lazily via STYLE_DEF, starting with this initial batch).
    println!(
        "[{}] Sending initial DOM ({} bytes, {} handlers, {} synced, {} state types)",
        peer_addr,
        initial_dom.len(),
        conn_state.handlers.len(),
        conn_state.synced_elements.len(),
        conn_state.states.len()
    );
    write.send(Message::Binary(initial_dom.to_vec())).await?;

    // Handle incoming messages
    let mut consecutive_decode_errors: u32 = 0;
    const MAX_CONSECUTIVE_DECODE_ERRORS: u32 = 10;
    let mut heartbeat = Heartbeat::new(idle_timeout, Instant::now());
    let revalidate_every = revalidate.as_ref().map(|(auth, _)| auth.revalidate_every());
    let mut next_revalidation = revalidate_every.map(|every| Instant::now() + every);
    // Delegated auth: when the identity was last confirmed (an outage is
    // tolerated for the grace period from here), and whether the current
    // outage was already logged.
    let mut confirmed_at = Instant::now();
    let mut outage_logged = false;
    // Stop racing the broadcast channel if it ever closes (avoids busy-looping
    // on a permanently-ready Err). It stays open for the connection's lifetime.
    let mut broadcast_open = true;

    loop {
        // Symbol-table ceiling (memory DoS guard): `sent_symbols` interns each
        // distinct text/class string sent to this client and is never evicted (the
        // wire indices are positional, so eviction would desync the client table).
        // A connection fed a torrent of unique strings (e.g. echoed user text) would
        // otherwise grow it without bound. Past the cap, drop the connection — a
        // reconnect starts the table fresh. The cap is far above any normal app's
        // string vocabulary, and the inbound rate limit (above) bounds how fast an
        // attacker can approach it.
        if conn_state.sent_symbols.len() > MAX_SENT_SYMBOLS {
            eprintln!(
                "[{}] Symbol table exceeded {} entries, disconnecting",
                peer_addr, MAX_SENT_SYMBOLS
            );
            break;
        }

        // Delegated auth: re-validate the handshake's credentials once per cache
        // TTL (so the validator is asked at most that often per credential). A
        // revoked identity closes the socket (4401); the client's reconnect is
        // then refused with 401 and, after its retries, it reloads onto the
        // login page. An unreachable validator is not a revocation: the socket
        // stays up for the outage grace from its last confirmation, then closes
        // with 1013 (try again later).
        if let (Some((auth, head)), Some(due)) = (revalidate.as_ref(), next_revalidation) {
            if Instant::now() >= due {
                use crate::delegated_auth::{
                    Validation, CLOSE_HUB_UNAVAILABLE, CLOSE_UNAUTHORIZED,
                };
                let close = match auth.verdict(head).await {
                    Validation::Valid(_) => {
                        confirmed_at = Instant::now();
                        outage_logged = false;
                        None
                    }
                    Validation::Revoked => {
                        println!("[{}] delegated auth: identity revoked, closing", peer_addr);
                        Some((CLOSE_UNAUTHORIZED, "unauthorized"))
                    }
                    Validation::Unavailable
                        if confirmed_at.elapsed() >= auth.outage_grace_period() =>
                    {
                        println!(
                            "[{}] delegated auth: validator unreachable past the grace period, closing",
                            peer_addr
                        );
                        Some((CLOSE_HUB_UNAVAILABLE, "identity provider unavailable"))
                    }
                    Validation::Unavailable => {
                        if !outage_logged {
                            outage_logged = true;
                            println!(
                                "[{}] delegated auth: validator unreachable, keeping the socket open",
                                peer_addr
                            );
                        }
                        None
                    }
                };
                if let Some((code, reason)) = close {
                    let frame = tokio_tungstenite::tungstenite::protocol::CloseFrame {
                        code: code.into(),
                        reason: reason.into(),
                    };
                    let _ = write.send(Message::Close(Some(frame))).await;
                    break;
                }
                next_revalidation = revalidate_every.map(|every| Instant::now() + every);
            }
        }
        let mut wait = heartbeat.wait(Instant::now());
        if let Some(due) = next_revalidation {
            wait = wait.min(due.saturating_duration_since(Instant::now()));
        }

        // Race the client read against the broadcast channel. A broadcast means
        // some state changed outside this connection's events (a background task
        // via `notify_all`, or another connection's persisted write); re-render
        // the affected state type and push the diff. Per-region hash dedup keeps
        // unchanged renders off the wire.
        let read_result = if broadcast_open {
            use futures::future::{select, Either};
            let read_fut = timeout(wait, read.next());
            let bcast_fut = broadcast_rx.recv();
            futures::pin_mut!(read_fut, bcast_fut);
            match select(read_fut, bcast_fut).await {
                Either::Left((res, _)) => res,
                Either::Right((Err(_), _)) => {
                    broadcast_open = false;
                    continue;
                }
                Either::Right((Ok(BroadcastMsg::Shutdown), _)) => {
                    let frame = tokio_tungstenite::tungstenite::protocol::CloseFrame {
                        code:
                            tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode::Away,
                        reason: "server shutting down".into(),
                    };
                    let _ = write.send(Message::Close(Some(frame))).await;
                    break;
                }
                Either::Right((
                    Ok(BroadcastMsg::StateChanged {
                        key,
                        state_type_id,
                        changes,
                    }),
                    _,
                )) => {
                    // Keyed (persisted) broadcasts inject the authoritative copy by
                    // key; keyless (global) ones render from this connection's state.
                    let inject = (!key.is_empty()).then_some(key.as_str());
                    let update =
                        conn_state.build_type_update(&shared, state_type_id, changes, inject)?;

                    if !update.is_empty() {
                        write.send(Message::Binary(update.to_vec())).await?;
                    }
                    // Sending is no sign of life from the peer: the heartbeat
                    // keeps counting, so a dead peer on a busy page is found too.
                    continue;
                }
            }
        } else {
            timeout(wait, read.next()).await
        };

        let msg = match read_result {
            Ok(Some(msg)) => {
                heartbeat.heard(Instant::now()); // any message = alive
                metrics.messages_received.inc();
                msg
            }
            Ok(None) => break, // stream ended
            Err(_) => match heartbeat.due(Instant::now()) {
                // Woken early to re-validate (handled at the top of the loop).
                None => continue,
                Some(Beat::Ping) => {
                    if write.send(Message::Ping(vec![])).await.is_err() {
                        break;
                    }
                    continue;
                }
                Some(Beat::Close) => {
                    println!("[{}] Heartbeat timeout, disconnecting", peer_addr);
                    break;
                }
            },
        };
        match msg {
            Ok(Message::Binary(data)) => {
                match ClientEvent::decode(&data) {
                    Ok(event) => {
                        consecutive_decode_errors = 0;

                        // Rate limit: drop well-formed events that exceed the per-connection
                        // token bucket before doing any handler/render/broadcast work. The
                        // client-side debounce is only advisory, so this is enforced here.
                        if !conn_state.allow_event() {
                            write.send(Message::Binary(EVENT_ACK.to_vec())).await?;
                            continue;
                        }

                        println!(
                            "[{}] Event: handler=0x{:02X} type={} target_ref={}",
                            peer_addr,
                            event.handler_idx,
                            event.event_type_name(),
                            event.target_ref
                        );

                        if let Some(handler) = conn_state.handlers.get(&event.handler_idx).cloned()
                        {
                            // Create EventContext from payload and param_bytes. The action key is
                            // (session, handler_id, param) — all present right here — so `defer()`
                            // can drive the lifecycle with no developer-authored key.
                            let action_key = ActionKey::new(
                                conn_state.session_id.clone(),
                                event.handler_idx,
                                event.param_bytes.clone(),
                            );
                            let ctx =
                                EventContext::new_with_params(event.payload, event.param_bytes)
                                    .with_session(conn_state.session_id.clone())
                                    .with_identity(conn_state.identity.clone())
                                    .with_action(Arc::clone(&shared), action_key.clone());
                            let state_type_id = handler.state_type_id();

                            // Execute the handler against its state (shared cache or memory)
                            // and learn whether it was shared/persisted (cache key).
                            let cache_key = conn_state.dispatch_handler(&shared, &handler, &ctx)?;

                            // Settle the action's phase now that the handler has returned and released
                            // any shared-state write lock it held. A deferred handler is marked
                            // `Loading` here (NOT inside `defer()`, which runs while a `&mut
                            // SharedState` handler still holds the shared-cache lock that
                            // `set_action_loading` re-enters — an in-handler set self-deadlocks),
                            // unless it was already resolved in the handler: that outcome is applied
                            // instead. A handler that did NOT defer clears any entry a prior deferred
                            // run left, so a stale spinner or error can't outlive a completed
                            // immediate click.
                            if ctx.was_deferred() {
                                ctx.settle_deferred();
                            } else if shared.action_phase(&action_key).is_some() {
                                shared.resolve_action(action_key, None);
                            }

                            // Re-render this handler's state type (TypeId-filtered; hash
                            // dedup skips identical output). Persisted/shared state is
                            // injected from the cache the handler just wrote.
                            let changes = handler.changes();
                            let update = conn_state.build_type_update(
                                &shared,
                                state_type_id,
                                changes,
                                cache_key.as_deref(),
                            )?;

                            if !update.is_empty() {
                                write.send(Message::Binary(update.to_vec())).await?;
                            }

                            // A handler may have requested a client navigation (e.g. it
                            // created a resource and wants the URL to reflect it). Flush
                            // it after the DOM update so the page is already in the new
                            // state when the URL changes.
                            if let Some(nav) = ctx.take_navigation() {
                                let mut buf = crate::protocol::OpcodeBuffer::new();
                                if nav.replace {
                                    buf.route_replace_inline(&nav.url);
                                } else {
                                    buf.route_push_inline(&nav.url);
                                }
                                write.send(Message::Binary(buf.finish().to_vec())).await?;
                                // The app's route state follows the new URL exactly as it
                                // would after a client-side navigation.
                                for update in conn_state.apply_route(
                                    &shared,
                                    route_handler.as_deref(),
                                    &nav.url,
                                )? {
                                    write.send(Message::Binary(update.to_vec())).await?;
                                }
                            }
                        } else {
                            eprintln!(
                                "[{}] No handler registered for index {}",
                                peer_addr, event.handler_idx
                            );
                        }
                    }
                    Err(e) => {
                        consecutive_decode_errors += 1;
                        eprintln!(
                            "[{}] Failed to decode event: {} ({}/{})",
                            peer_addr, e, consecutive_decode_errors, MAX_CONSECUTIVE_DECODE_ERRORS
                        );
                        if consecutive_decode_errors >= MAX_CONSECUTIVE_DECODE_ERRORS {
                            eprintln!(
                                "[{}] Too many consecutive decode errors, disconnecting",
                                peer_addr
                            );
                            break;
                        }
                    }
                }
                // Every event is acknowledged once its effects are on the wire, so the
                // client knows when to release the control it marked busy on the tap
                // (an event that changed nothing would otherwise get no answer at all).
                write.send(Message::Binary(EVENT_ACK.to_vec())).await?;
            }
            Ok(Message::Text(text)) => {
                // Route changes also drive a re-render (and possibly a broadcast), so
                // they draw from the same per-connection rate budget as events.
                if !conn_state.allow_event() {
                    continue;
                }
                if let Some(path) = text.strip_prefix('R') {
                    if route_handler.is_some() {
                        println!("[{}] Route: {}", peer_addr, path);
                    }
                    for update in conn_state.apply_route(&shared, route_handler.as_deref(), path)? {
                        write.send(Message::Binary(update.to_vec())).await?;
                    }
                } else {
                    println!("[{}] Text message (unexpected): {}", peer_addr, text);
                }
            }
            Ok(Message::Ping(data)) => {
                write.send(Message::Pong(data)).await?;
            }
            Ok(Message::Pong(_)) => {}
            Ok(Message::Close(_)) => {
                break;
            }
            Ok(Message::Frame(_)) => {}
            Err(e) => {
                eprintln!("[{}] Error receiving message: {}", peer_addr, e);
                break;
            }
        }
    }

    // Cache session state for potential reconnection
    let session_states = conn_state.take_states();
    shared.cache_session(&conn_state.session_id, session_states);

    // Cleanup happens automatically via ConnectionGuard drop

    Ok(())
}

#[cfg(test)]
mod auth_tests {
    use super::{
        delegated_refusal_log, metrics_request, request_body, request_line, rewrite_proxy_head,
        route_path, url_decode, AuthGate,
    };

    #[test]
    fn url_decode_handles_plus_and_percent() {
        assert_eq!(url_decode("hello"), "hello");
        assert_eq!(url_decode("a+b"), "a b");
        assert_eq!(url_decode("p%40ss%2Fword"), "p@ss/word");
    }

    #[test]
    fn proxy_head_strips_the_prefix_and_preserves_the_rest() {
        let head = b"GET /preview/ws-abc/dash?x=1 HTTP/1.1\r\nHost: h\r\n\r\n";
        let out = rewrite_proxy_head(head, "/preview/ws-abc");
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "GET /dash?x=1 HTTP/1.1\r\nHost: h\r\n\r\n"
        );
        // The bare mount point becomes root.
        let bare = b"GET /preview/ws-abc HTTP/1.1\r\n\r\n";
        assert!(
            String::from_utf8(rewrite_proxy_head(bare, "/preview/ws-abc"))
                .unwrap()
                .starts_with("GET / HTTP/1.1")
        );
        // A WebSocket upgrade line is rewritten the same way (headers untouched → still upgrades).
        let ws = b"GET /preview/ws-abc/ HTTP/1.1\r\nUpgrade: websocket\r\n\r\n";
        let got = String::from_utf8(rewrite_proxy_head(ws, "/preview/ws-abc")).unwrap();
        assert!(got.starts_with("GET / HTTP/1.1"));
        assert!(got.contains("Upgrade: websocket"));
    }

    #[test]
    fn route_path_of_origin_and_absolute_targets() {
        assert_eq!(route_path("/posts/x"), "/posts/x");
        assert_eq!(route_path("/posts/x?ref=feed#top"), "/posts/x");
        assert_eq!(route_path("/go?to=http://elsewhere/x"), "/go");
        assert_eq!(route_path("http://host/posts/x"), "/posts/x");
        assert_eq!(route_path("https://host:8443/posts/x?y=/z"), "/posts/x");
        assert_eq!(route_path("http://host"), "/");
        assert_eq!(route_path("http://host?a=/b"), "/");
        assert_eq!(route_path(""), "");
    }

    #[test]
    fn metrics_requests_match_like_the_public_route() {
        assert_eq!(
            metrics_request("GET /metrics HTTP/1.1\r\n\r\n"),
            Some(false)
        );
        assert_eq!(
            metrics_request("GET /metrics?x=1 HTTP/1.1\r\n\r\n"),
            Some(false)
        );
        assert_eq!(
            metrics_request("HEAD /metrics HTTP/1.1\r\n\r\n"),
            Some(true)
        );
        assert_eq!(metrics_request("POST /metrics HTTP/1.1\r\n\r\n"), None);
        assert_eq!(metrics_request("GET /metrics/x HTTP/1.1\r\n\r\n"), None);
    }

    #[test]
    fn an_outage_is_not_logged_as_a_refused_credential() {
        assert!(delegated_refusal_log(false).contains("credential refused"));
        assert!(!delegated_refusal_log(true).contains("refused"));
        assert!(delegated_refusal_log(true).contains("unavailable"));
    }

    #[test]
    fn request_line_and_body_parse() {
        let req = "POST /login HTTP/1.1\r\nHost: x\r\n\r\nusername=a&password=b";
        assert_eq!(request_line(req), ("POST", "/login"));
        assert_eq!(request_body(req), "username=a&password=b");
        assert_eq!(request_line("GET / HTTP/1.1\r\n\r\n"), ("GET", "/"));
    }

    #[test]
    fn login_issues_token_only_for_correct_credentials() {
        let gate = AuthGate::new("admin".to_string(), "secret".to_string());
        assert!(gate.login("username=admin&password=secret").is_some());
        assert!(gate.login("username=admin&password=wrong").is_none());
        assert!(gate.login("username=other&password=secret").is_none());
        assert!(gate.login("password=secret").is_none());
    }

    #[test]
    fn session_valid_only_with_issued_cookie() {
        let gate = AuthGate::new("admin".to_string(), "secret".to_string());
        let token = gate.login("username=admin&password=secret").expect("login");
        let signed = format!("GET / HTTP/1.1\r\nCookie: rwire_auth={token}\r\n\r\n");
        assert!(gate.has_session(&signed));
        assert!(!gate.has_session("GET / HTTP/1.1\r\n\r\n"));
        assert!(!gate.has_session("GET / HTTP/1.1\r\nCookie: rwire_auth=forged\r\n\r\n"));
        // Logout invalidates the token.
        gate.logout(&signed);
        assert!(!gate.has_session(&signed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_visitor_mode_cookie_replaces_the_initial_mode() {
        use crate::theme::{Theme, ThemeMode};
        let app = Some(Arc::new(Theme::new().mode(ThemeMode::System)));
        let req = |cookie: &str| format!("GET / HTTP/1.1\r\nHost: x\r\nCookie: {cookie}\r\n\r\n");
        let mode = |t: Option<Arc<Theme>>| t.map(|t| t.mode);
        assert_eq!(
            mode(theme_in_visitor_mode(
                app.clone(),
                &req("sid=1; rw_mode=dark")
            )),
            Some(ThemeMode::Dark)
        );
        assert_eq!(
            mode(theme_in_visitor_mode(app.clone(), &req("rw_mode=light"))),
            Some(ThemeMode::Light)
        );
        // No cookie, or a value that names no mode: the app's mode.
        assert_eq!(
            mode(theme_in_visitor_mode(app.clone(), &req("sid=1"))),
            Some(ThemeMode::System)
        );
        assert_eq!(
            mode(theme_in_visitor_mode(app, &req("rw_mode=sepia"))),
            Some(ThemeMode::System)
        );
        // No theme configured: nothing to switch.
        assert!(theme_in_visitor_mode(None, &req("rw_mode=dark")).is_none());
    }

    #[test]
    fn each_mode_gets_its_own_page() {
        use crate::theme::{Theme, ThemeMode};
        let pages = Pages {
            default: Page::fixed("system".into()),
            modes: vec![
                (ThemeMode::Light, Page::fixed("light".into())),
                (ThemeMode::Dark, Page::fixed("dark".into())),
            ],
        };
        let html = |p: &Page| match p {
            Page::Fixed { html, .. } => html.clone(),
            _ => unreachable!(),
        };
        let theme = |m| Theme::new().mode(m);
        assert_eq!(html(pages.for_mode(Some(&theme(ThemeMode::Dark)))), "dark");
        assert_eq!(
            html(pages.for_mode(Some(&theme(ThemeMode::Light)))),
            "light"
        );
        assert_eq!(
            html(pages.for_mode(Some(&theme(ThemeMode::System)))),
            "system"
        );
        assert_eq!(html(pages.for_mode(None)), "system");
    }

    /// A capsule whose gzip failed at startup is sent as it is, flagged as
    /// such, even to a client that takes gzip; with gzip, the packed one is.
    #[test]
    fn a_page_without_its_gzip_goes_uncompressed() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let root = || ElementBuilder::new(crate::El::Div);
        let plain = Page::Fixed {
            html: "<p>x</p>".into(),
            gzip: None,
        };
        let (status, body, gzipped) = plain.render(&root, &shared, "/", true, true).unwrap();
        assert_eq!(status, "200 OK");
        assert_eq!(&*body, b"<p>x</p>");
        assert!(!gzipped);
        let packed = Page::fixed("<p>x</p>".into());
        let (_, body, gzipped) = packed.render(&root, &shared, "/", true, true).unwrap();
        assert!(gzipped);
        assert_eq!(&body[..2], &[0x1f, 0x8b], "gzip magic");
    }

    #[test]
    fn action_loading_then_success_clears_to_idle() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let key = ActionKey::new("s".into(), 0x42, Vec::new());
        assert_eq!(shared.action_phase(&key), None, "starts idle");
        shared.set_action_loading(key.clone());
        assert_eq!(shared.action_phase(&key), Some(Phase::Loading));
        shared.resolve_action(key.clone(), None);
        assert_eq!(shared.action_phase(&key), None, "success removes the entry");
    }

    #[test]
    fn action_error_records_the_message() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let key = ActionKey::new("s".into(), 1, b"row".to_vec());
        shared.set_action_loading(key.clone());
        shared.resolve_action(key.clone(), Some("working tree is dirty".into()));
        assert_eq!(
            shared.action_phase(&key),
            Some(Phase::Errored("working tree is dirty".into()))
        );
    }

    #[test]
    fn timeout_backstop_only_fails_still_loading_actions() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let key = ActionKey::new("s".into(), 2, Vec::new());
        // No entry → no-op.
        shared.fail_action_if_loading(key.clone(), "timed out");
        assert_eq!(shared.action_phase(&key), None);
        // Loading → failed.
        shared.set_action_loading(key.clone());
        shared.fail_action_if_loading(key.clone(), "timed out");
        assert_eq!(
            shared.action_phase(&key),
            Some(Phase::Errored("timed out".into()))
        );
        // Already resolved (not Loading) → the backstop must not clobber the real outcome.
        shared.fail_action_if_loading(key.clone(), "second message");
        assert_eq!(
            shared.action_phase(&key),
            Some(Phase::Errored("timed out".into()))
        );
    }

    #[test]
    fn dropping_a_session_clears_only_its_actions() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let a = ActionKey::new("a".into(), 1, Vec::new());
        let b = ActionKey::new("b".into(), 1, Vec::new());
        shared.set_action_loading(a.clone());
        shared.set_action_loading(b.clone());
        shared.drop_action_session("a");
        assert_eq!(shared.action_phase(&a), None);
        assert_eq!(shared.action_phase(&b), Some(Phase::Loading));
    }

    #[test]
    fn apply_base_path_folds_a_prefix_and_drops_empty() {
        // A prefix with no prior config forces a default (styled) capsule carrying the base.
        assert_eq!(
            apply_base_path(None, Some("/preview/x".to_owned()))
                .unwrap()
                .base_path,
            "/preview/x"
        );
        // A prefix merges into an existing config.
        assert_eq!(
            apply_base_path(Some(CapsuleConfig::new()), Some("/preview/x".to_owned()))
                .unwrap()
                .base_path,
            "/preview/x"
        );
        // Empty / "/"-only / whitespace prefixes are a no-op — no config is conjured.
        assert!(apply_base_path(None, Some(String::new())).is_none());
        assert!(apply_base_path(None, Some("/".to_owned())).is_none());
        assert!(apply_base_path(None, Some("   ".to_owned())).is_none());
        // No prefix leaves the config untouched (present or absent).
        assert!(apply_base_path(None, None).is_none());
        assert!(apply_base_path(Some(CapsuleConfig::new()), None).is_some());
    }

    #[test]
    fn base_path_is_order_independent_on_the_builder() {
        use crate::builder::el;
        use crate::protocol::El;

        // Set base_path BEFORE .root()/.capsule_config() — via ServerBuilder::base_path (alongside
        // bind). The base rides through as its own field, untouched by the later capsule_config.
        let before = Server::bind("127.0.0.1:0")
            .unwrap()
            .base_path("/preview/x")
            .root(|| el(El::Div))
            .capsule_config(CapsuleConfig::new());
        assert_eq!(
            apply_base_path(before.capsule_config, before.base_path)
                .unwrap()
                .base_path,
            "/preview/x"
        );

        // Set base_path AFTER .capsule_config() — via ServerWithRoot::base_path. This is the order
        // the old immediate-merge silently clobbered; now both land the same prefix.
        let after = Server::bind("127.0.0.1:0")
            .unwrap()
            .root(|| el(El::Div))
            .capsule_config(CapsuleConfig::new())
            .base_path("/preview/x");
        assert_eq!(
            apply_base_path(after.capsule_config, after.base_path)
                .unwrap()
                .base_path,
            "/preview/x"
        );
    }

    #[test]
    fn session_cache_is_bounded() {
        // Churning distinct sessions must not grow the reconnect cache without
        // bound (memory DoS guard). Insert past the cap and confirm it holds.
        let shared = SharedServerState::new(Duration::from_millis(100));
        for i in 0..(MAX_CACHED_SESSIONS + 50) {
            let mut states: HashMap<TypeId, Box<dyn Any + Send + Sync>> = HashMap::new();
            states.insert(TypeId::of::<i32>(), Box::new(i as i32));
            shared.cache_session(&format!("sess-{i}"), states);
        }
        let len = shared
            .session_state_cache
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .len();
        assert!(
            len <= MAX_CACHED_SESSIONS,
            "cache grew past cap: {len} > {MAX_CACHED_SESSIONS}"
        );
    }

    #[test]
    fn event_rate_limit_caps_a_flood() {
        // A fresh connection may burst, but a tight flood is capped near the bucket
        // capacity rather than processed unbounded.
        let mut conn = ConnectionState::new(1, SessionId::new("a".repeat(32)));
        let mut allowed = 0usize;
        for _ in 0..10_000 {
            if conn.allow_event() {
                allowed += 1;
            }
        }
        // The initial burst is honored...
        assert!(
            allowed >= EVENT_BUCKET_CAPACITY as usize,
            "expected at least the burst capacity to pass, got {allowed}"
        );
        // ...but the flood is throttled far below the 10k attempts (tiny refill only).
        assert!(
            allowed < EVENT_BUCKET_CAPACITY as usize + 100,
            "flood not capped: {allowed} allowed out of 10000"
        );
    }

    #[derive(Default)]
    struct SharedCounter {
        n: i32,
    }
    impl State for SharedCounter {
        const STORAGE_TYPE: StorageType = StorageType::Shared;
        const TABLE_NAME: &'static str = "shared_counter";
    }

    #[test]
    fn update_shared_mutates_and_broadcasts() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let (tx, rx) = async_channel::bounded::<BroadcastMsg>(8);
        shared.register_connection(1, tx);
        shared.subscribe(1, "__shared__:shared_counter");

        shared.update_shared::<SharedCounter>(|s| s.n = 42);

        // Subscribed connection is notified.
        let msg = rx.try_recv().unwrap();
        assert!(matches!(
            msg,
            BroadcastMsg::StateChanged { ref key, .. } if key == "__shared__:shared_counter"
        ));

        // The single shared instance was mutated in place.
        let cache = shared.shared_cache.read().unwrap();
        let value = cache
            .get("__shared__:shared_counter")
            .unwrap()
            .downcast_ref::<SharedCounter>()
            .unwrap();
        assert_eq!(value.n, 42);
    }

    #[test]
    fn shared_cache_key_per_storage_type() {
        assert_eq!(
            shared_cache_key(StorageType::Memory, Some("t"), "sess"),
            None
        );
        assert_eq!(
            shared_cache_key(StorageType::Persisted, Some("notes"), "sess"),
            Some("notes:sess".to_string())
        );
        assert_eq!(
            shared_cache_key(StorageType::Shared, Some("metrics"), "sess"),
            Some("__shared__:metrics".to_string())
        );
    }

    #[test]
    fn test_shared_state_new() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        assert!(shared.shared_cache.read().unwrap().is_empty());
        assert!(shared.dirty_keys.read().unwrap().is_empty());
        assert_eq!(shared.persist_interval, Duration::from_millis(100));
    }

    #[test]
    fn test_connection_id_generation() {
        let shared = SharedServerState::new(Duration::from_millis(100));
        let id1 = shared.next_connection_id();
        let id2 = shared.next_connection_id();
        let id3 = shared.next_connection_id();
        assert_eq!(id1, 1);
        assert_eq!(id2, 2);
        assert_eq!(id3, 3);
    }

    #[test]
    fn test_dirty_key_tracking() {
        let shared = SharedServerState::new(Duration::from_millis(100));

        assert!(!shared.has_dirty());
        assert_eq!(shared.dirty_count(), 0);

        shared.mark_dirty("key1");
        shared.mark_dirty("key2");

        assert!(shared.has_dirty());
        assert_eq!(shared.dirty_count(), 2);

        let drained = shared.drain_dirty();
        assert_eq!(drained.len(), 2);
        assert!(drained.contains(&"key1".to_string()));
        assert!(drained.contains(&"key2".to_string()));

        assert!(!shared.has_dirty());
        assert_eq!(shared.dirty_count(), 0);
    }

    #[test]
    fn test_state_insertion() {
        let shared = SharedServerState::new(Duration::from_millis(100));

        assert!(!shared.has_state("test:abc"));

        shared.insert_state("test:abc".to_string(), Box::new(42i32));

        assert!(shared.has_state("test:abc"));
    }

    #[test]
    fn test_subscription_management() {
        let shared = SharedServerState::new(Duration::from_millis(100));

        let (tx1, rx1) = async_channel::bounded::<BroadcastMsg>(10);
        let (tx2, rx2) = async_channel::bounded::<BroadcastMsg>(10);

        shared.register_connection(1, tx1);
        shared.register_connection(2, tx2);

        shared.subscribe(1, "key1");
        shared.subscribe(2, "key1");

        // Broadcast from connection 1 - should NOT reach connection 1
        shared.broadcast("key1", TypeId::of::<i32>(), ChangeSet::all(), 1);

        // Connection 1 should NOT receive (sender excluded)
        assert!(rx1.is_empty());

        // Connection 2 SHOULD receive
        assert!(!rx2.is_empty());
        let msg = rx2.try_recv().unwrap();
        assert!(matches!(msg, BroadcastMsg::StateChanged { key, .. } if key == "key1"));
    }

    #[test]
    fn test_broadcast_ignores_unsubscribed() {
        let shared = SharedServerState::new(Duration::from_millis(100));

        let (tx1, rx1) = async_channel::bounded::<BroadcastMsg>(10);
        let (tx2, rx2) = async_channel::bounded::<BroadcastMsg>(10);

        shared.register_connection(1, tx1);
        shared.register_connection(2, tx2);

        // Only connection 1 subscribes
        shared.subscribe(1, "key1");

        // Broadcast from connection 1
        shared.broadcast("key1", TypeId::of::<i32>(), ChangeSet::all(), 1);

        // Neither should receive (1 is sender, 2 not subscribed)
        assert!(rx1.is_empty());
        assert!(rx2.is_empty());
    }

    #[test]
    fn test_unregister_cleans_subscriptions() {
        let shared = SharedServerState::new(Duration::from_millis(100));

        let (tx, _rx) = async_channel::bounded::<BroadcastMsg>(10);
        shared.register_connection(1, tx);

        shared.subscribe(1, "key1");
        shared.subscribe(1, "key2");

        {
            let subs = shared.subscriptions.read().unwrap();
            assert!(subs.get("key1").is_some_and(|v| v.contains(&1)));
            assert!(subs.get("key2").is_some_and(|v| v.contains(&1)));
        }

        shared.unregister_connection(1);

        {
            let subs = shared.subscriptions.read().unwrap();
            assert!(!subs.get("key1").is_some_and(|v| v.contains(&1)));
            assert!(!subs.get("key2").is_some_and(|v| v.contains(&1)));
        }
    }

    #[test]
    fn test_broadcast_drops_when_channel_full() {
        let shared = SharedServerState::new(Duration::from_millis(100));

        // Small channel size
        let (tx, rx) = async_channel::bounded::<BroadcastMsg>(2);
        shared.register_connection(1, tx);
        shared.subscribe(1, "key");

        // Fill channel (broadcast from connection 0, so connection 1 receives)
        shared.broadcast("key", TypeId::of::<i32>(), ChangeSet::all(), 0);
        shared.broadcast("key", TypeId::of::<i32>(), ChangeSet::all(), 0);

        // Third should be dropped (no panic, no block)
        shared.broadcast("key", TypeId::of::<i32>(), ChangeSet::all(), 0);

        assert_eq!(rx.len(), 2);
    }

    #[cfg(feature = "persist")]
    #[test]
    fn test_persist_dirty_with_registered_type() {
        use crate::persist::{PersistableType, SqliteStore};

        let store = SqliteStore::memory().unwrap();

        // Register a simple persistable type
        let persistable = PersistableType {
            table_name: "counters",
            schema: &["CREATE TABLE IF NOT EXISTS counters (id TEXT PRIMARY KEY, value INTEGER NOT NULL DEFAULT 0)"],
            type_id: TypeId::of::<i32>(),
            key_field: "id",
            load_fn: |conn, key| {
                use crate::persist::PersistError;
                use rusqlite::Error as SqliteError;
                match conn.query_row(
                    "SELECT value FROM counters WHERE id = ?",
                    [key],
                    |row| row.get::<_, i32>(0),
                ) {
                    Ok(value) => Ok(Some(Box::new(value))),
                    Err(SqliteError::QueryReturnedNoRows) => Ok(None),
                    Err(e) => Err(PersistError::Sqlite(e)),
                }
            },
            save_fn: |conn, key, state| {
                use crate::persist::PersistError;
                let value = state.downcast_ref::<i32>().ok_or(PersistError::TypeMismatch)?;
                conn.execute(
                    "INSERT INTO counters (id, value) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET value = excluded.value",
                    rusqlite::params![key, value],
                )?;
                Ok(())
            },
            default_fn: || Box::new(0i32),
        };

        store.register(persistable);
        store.ensure_schema().unwrap();

        let shared = SharedServerState::new(Duration::from_millis(100));

        // Insert state into cache
        shared.insert_state("counters:test1".to_string(), Box::new(42i32));
        shared.mark_dirty("counters:test1");

        // Persist dirty state
        let count = shared.persist_dirty(&store).unwrap();
        assert_eq!(count, 1);

        // Verify no longer dirty
        assert!(!shared.has_dirty());

        // Verify in database
        let conn = store.connection();
        let conn = conn.lock().unwrap();
        let value: i32 = conn
            .query_row("SELECT value FROM counters WHERE id = 'test1'", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(value, 42);
    }

    #[cfg(feature = "persist")]
    #[test]
    fn test_persist_dirty_empty() {
        use crate::persist::SqliteStore;

        let store = SqliteStore::memory().unwrap();
        let shared = SharedServerState::new(Duration::from_millis(100));

        // No dirty keys
        let count = shared.persist_dirty(&store).unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn test_extract_cookie_from_request() {
        // Standard case
        let request = "GET / HTTP/1.1\r\nHost: localhost\r\nCookie: rwire_sid=abc123\r\n\r\n";
        let cookie = super::extract_cookie_from_request(request);
        assert_eq!(cookie, Some("rwire_sid=abc123".to_string()));

        // Case-insensitive
        let request = "GET / HTTP/1.1\r\nhost: localhost\r\ncookie: rwire_sid=def456\r\n\r\n";
        let cookie = super::extract_cookie_from_request(request);
        assert_eq!(cookie, Some("rwire_sid=def456".to_string()));

        // No cookie header
        let request = "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n";
        let cookie = super::extract_cookie_from_request(request);
        assert_eq!(cookie, None);

        // Multiple cookies
        let request = "GET / HTTP/1.1\r\nCookie: foo=bar; rwire_sid=xyz789; other=value\r\n\r\n";
        let cookie = super::extract_cookie_from_request(request);
        assert_eq!(
            cookie,
            Some("foo=bar; rwire_sid=xyz789; other=value".to_string())
        );
    }

    #[test]
    fn the_heartbeat_pings_then_closes_a_silent_peer() {
        use super::{Beat, Heartbeat};
        let t0 = std::time::Instant::now();
        let s = |secs| t0 + Duration::from_secs(secs);
        let mut hb = Heartbeat::new(Duration::from_secs(60), t0);
        assert_eq!(hb.wait(t0), Duration::from_secs(30));
        assert_eq!(hb.due(s(29)), None, "not yet");
        assert_eq!(
            hb.due(s(30)),
            Some(Beat::Ping),
            "silent for half the timeout"
        );
        assert_eq!(hb.wait(s(30)), Duration::from_secs(30));
        assert_eq!(hb.due(s(59)), None);
        assert_eq!(hb.due(s(60)), Some(Beat::Close), "no answer by the timeout");
    }

    #[test]
    fn the_heartbeat_floors_the_idle_timeout() {
        use super::Heartbeat;
        // A struct-literal config skips the builder's floor; the heartbeat
        // applies it too.
        let t0 = std::time::Instant::now();
        let mut hb = Heartbeat::new(Duration::ZERO, t0);
        assert_eq!(hb.wait(t0), crate::config::MIN_IDLE_TIMEOUT / 2);
        assert_eq!(hb.due(t0), None, "no ping at once");
    }

    #[test]
    fn an_answer_keeps_the_peer() {
        use super::{Beat, Heartbeat};
        let t0 = std::time::Instant::now();
        let s = |secs| t0 + Duration::from_secs(secs);
        let mut hb = Heartbeat::new(Duration::from_secs(60), t0);
        assert_eq!(hb.due(s(30)), Some(Beat::Ping));
        hb.heard(s(31)); // the Pong
        assert_eq!(hb.due(s(60)), None, "the wait restarts from the answer");
        assert_eq!(hb.due(s(61)), Some(Beat::Ping), "a new round, not a close");
        hb.heard(s(70));
        assert_eq!(hb.due(s(100)), Some(Beat::Ping));
    }

    #[test]
    fn test_forwarded_https() {
        // Proxy signals HTTPS → Secure cookie.
        assert!(super::forwarded_https(
            "GET / HTTP/1.1\r\nX-Forwarded-Proto: https\r\n\r\n"
        ));
        // Case-insensitive header name and value.
        assert!(super::forwarded_https(
            "GET / HTTP/1.1\r\nx-forwarded-proto: HTTPS\r\n\r\n"
        ));
        // Proxy chain: first value is authoritative.
        assert!(super::forwarded_https(
            "GET / HTTP/1.1\r\nX-Forwarded-Proto: https, http\r\n\r\n"
        ));
        // Plain HTTP (header absent or http) → not secure.
        assert!(!super::forwarded_https(
            "GET / HTTP/1.1\r\nHost: localhost\r\n\r\n"
        ));
        assert!(!super::forwarded_https(
            "GET / HTTP/1.1\r\nX-Forwarded-Proto: http\r\n\r\n"
        ));
    }

    #[test]
    fn origin_gate_same_origin_passes() {
        assert!(origin_allowed(
            "http://localhost:9000",
            Some("localhost:9000"),
            &[]
        ));
        assert!(origin_allowed(
            "https://app.example.com",
            Some("app.example.com"),
            &[]
        ));
        // default ports normalize
        assert!(origin_allowed(
            "https://app.example.com",
            Some("app.example.com:443"),
            &[]
        ));
        assert!(origin_allowed(
            "HTTP://LOCALHOST:9000",
            Some("localhost:9000"),
            &[]
        ));
    }

    #[test]
    fn origin_gate_cross_origin_rejected() {
        assert!(!origin_allowed(
            "http://evil.example",
            Some("localhost:9000"),
            &[]
        ));
        // same host, different explicit port = different origin
        assert!(!origin_allowed(
            "http://localhost:3000",
            Some("localhost:9000"),
            &[]
        ));
        assert!(!origin_allowed("null", Some("localhost:9000"), &[]));
        assert!(!origin_allowed(
            "chrome-extension://abc",
            Some("localhost:9000"),
            &[]
        ));
        assert!(!origin_allowed("http://localhost:9000", None, &[]));
    }

    #[test]
    fn origin_gate_allowlist_passes_cross_origin() {
        let allowed = vec!["https://embed.example.com".to_string()];
        assert!(origin_allowed(
            "https://embed.example.com",
            Some("api.other.com"),
            &allowed
        ));
        assert!(origin_allowed(
            "https://embed.example.com/",
            Some("api.other.com"),
            &allowed
        ));
        assert!(!origin_allowed(
            "https://evil.example.com",
            Some("api.other.com"),
            &allowed
        ));
    }

    #[cfg(feature = "persist")]
    #[test]
    fn test_flush_all_dirty() {
        use crate::persist::{PersistableType, SqliteStore};

        let store = SqliteStore::memory().unwrap();

        let persistable = PersistableType {
            table_name: "counters",
            schema: &["CREATE TABLE IF NOT EXISTS counters (id TEXT PRIMARY KEY, value INTEGER NOT NULL DEFAULT 0)"],
            type_id: TypeId::of::<i32>(),
            key_field: "id",
            load_fn: |conn, key| {
                use crate::persist::PersistError;
                use rusqlite::Error as SqliteError;
                match conn.query_row(
                    "SELECT value FROM counters WHERE id = ?",
                    [key],
                    |row| row.get::<_, i32>(0),
                ) {
                    Ok(value) => Ok(Some(Box::new(value))),
                    Err(SqliteError::QueryReturnedNoRows) => Ok(None),
                    Err(e) => Err(PersistError::Sqlite(e)),
                }
            },
            save_fn: |conn, key, state| {
                use crate::persist::PersistError;
                let value = state.downcast_ref::<i32>().ok_or(PersistError::TypeMismatch)?;
                conn.execute(
                    "INSERT INTO counters (id, value) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET value = excluded.value",
                    rusqlite::params![key, value],
                )?;
                Ok(())
            },
            default_fn: || Box::new(0i32),
        };

        store.register(persistable);
        store.ensure_schema().unwrap();

        let shared = SharedServerState::new(Duration::from_millis(100));

        // Insert multiple states
        shared.insert_state("counters:a".to_string(), Box::new(1i32));
        shared.insert_state("counters:b".to_string(), Box::new(2i32));
        shared.insert_state("counters:c".to_string(), Box::new(3i32));

        shared.mark_dirty("counters:a");
        shared.mark_dirty("counters:b");
        shared.mark_dirty("counters:c");

        // Flush all dirty
        let count = shared.flush_all_dirty(&store, 3).unwrap();
        assert_eq!(count, 3);

        // Verify all persisted
        assert!(!shared.has_dirty());

        // Verify in database
        let conn = store.connection();
        let conn = conn.lock().unwrap();
        let total: i32 = conn
            .query_row("SELECT COUNT(*) FROM counters", [], |row| row.get(0))
            .unwrap();
        assert_eq!(total, 3);
    }
}
