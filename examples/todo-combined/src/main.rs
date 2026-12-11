//! Todo Combined Example - Full TodoMVC with EventContext and ItemRef support.
//!
//! This example demonstrates two storage types with full TodoMVC functionality:
//! 1. **Memory Todo** - Server-side state with text input (session state)
//! 2. **Persisted Todo** - SQLite-backed, survives restart (data state)
//!
//! Key features demonstrated:
//! - Text input capture via EventContext
//! - Item-specific actions using ItemRef and iter_with_ref()
//! - Type-safe event binding with on_ref()
//!
//! Run with: `cargo run -p todo-combined`
//! Open: http://127.0.0.1:9000

use rwire::{
    el, handler, persist_task, renderer, theme, CapsuleConfig, El, ElementBuilder, Ev, HandlerSpec,
    ItemRef, IterWithRef, PersistError, PersistableType, Server, SqliteStore, St, State, Theme,
};
use rwire_components::{Button, ButtonSize, Card, CardPadding, Checkbox, Gap, Input, Stack, Text};
use serde::{Deserialize, Serialize};
use std::any::{Any, TypeId};
use std::sync::Arc;
use std::time::Duration;

// ============================================================================
// Memory State - Server-side, per-session with text input support
// ============================================================================

/// Memory state for session-scoped todo items.
///
/// This state lives on the server and is lost when the connection closes.
/// Demonstrates text input capture and item-specific actions using ItemRef.
#[derive(State, Default)]
#[storage(memory)]
struct MemoryTodoState {
    items: Vec<MemoryTodoItem>,
    input_value: String,
}

/// A todo item - no ID needed since ItemRef tracks items by index.
#[derive(Clone, Default)]
struct MemoryTodoItem {
    text: String,
    done: bool,
}

/// Handler with EventContext - captures text input value
#[handler]
fn update_memory_input(state: &mut MemoryTodoState, ctx: &EventContext) {
    if let Some(text) = ctx.text() {
        state.input_value = text.to_string();
    }
}

/// Handler with EventContext - adds todo from input
#[handler]
fn add_memory_item(state: &mut MemoryTodoState, ctx: &EventContext) {
    // Try to get text from form field or direct input
    let text = ctx
        .field("todo")
        .or_else(|| ctx.text())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            // Fallback to stored input value
            if !state.input_value.is_empty() {
                Some(std::mem::take(&mut state.input_value))
            } else {
                None
            }
        });

    if let Some(text) = text {
        // No ID needed - ItemRef tracks items by their index in the Vec
        state.items.push(MemoryTodoItem { text, done: false });
        state.input_value.clear();
    }
}

/// Handler with ItemRef - toggles specific item by index
/// This is the new cleaner API using on_ref() and ItemRef
#[handler]
fn toggle_memory_item(state: &mut MemoryTodoState, ctx: &EventContext) {
    if let Some(item_ref) = ctx.item_ref::<MemoryTodoItem>() {
        if let Some(item) = item_ref.get_mut(&mut state.items) {
            item.done = !item.done;
        }
    }
}

/// Handler with ItemRef - deletes specific item by index
#[handler]
fn delete_memory_item(state: &mut MemoryTodoState, ctx: &EventContext) {
    if let Some(item_ref) = ctx.item_ref::<MemoryTodoItem>() {
        if item_ref.get(&state.items).is_some() {
            state.items.remove(item_ref.index());
        }
    }
}

#[handler]
fn clear_memory_completed(state: &mut MemoryTodoState) {
    state.items.retain(|item| !item.done);
}

// ============================================================================
// Persisted State - SQLite-backed, survives restart
// ============================================================================

/// Persisted state for durable todo items.
///
/// This state demonstrates the persistence architecture:
/// - Memory-first: State lives in SharedServerState.shared_cache for instant access
/// - Background persistence: Dirty keys are persisted asynchronously via persist_task
/// - Normalized schema: Vec<T> fields become child tables (todos_items)
///
/// The state is keyed by session_id, so each browser session has its own todo list.
/// Data survives server restarts via SQLite persistence.
#[derive(State, Default, Clone, Serialize, Deserialize)]
#[storage(persisted, table = "todos", key = "session_id")]
struct PersistedTodoState {
    #[serde(default)]
    session_id: String,
    items: Vec<PersistedTodoItem>,
}

/// A persisted todo item - no ID needed since ItemRef tracks items by index.
#[derive(Clone, Default, Serialize, Deserialize)]
struct PersistedTodoItem {
    text: String,
    done: bool,
}

/// Handler with EventContext - adds todo from form submission
#[handler]
fn add_persisted_item(state: &mut PersistedTodoState, ctx: &EventContext) {
    let text = ctx
        .field("todo")
        .or_else(|| ctx.text())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    if let Some(text) = text {
        // No ID needed - ItemRef tracks items by their index in the Vec
        state.items.push(PersistedTodoItem {
            text: text.to_string(),
            done: false,
        });
    }
}

/// Handler with ItemRef - toggles specific item by index
#[handler]
fn toggle_persisted_item(state: &mut PersistedTodoState, ctx: &EventContext) {
    if let Some(item_ref) = ctx.item_ref::<PersistedTodoItem>() {
        if let Some(item) = item_ref.get_mut(&mut state.items) {
            item.done = !item.done;
        }
    }
}

/// Handler with ItemRef - deletes specific item by index
#[handler]
fn delete_persisted_item(state: &mut PersistedTodoState, ctx: &EventContext) {
    if let Some(item_ref) = ctx.item_ref::<PersistedTodoItem>() {
        if item_ref.get(&state.items).is_some() {
            state.items.remove(item_ref.index());
        }
    }
}

#[handler]
fn clear_persisted_completed(state: &mut PersistedTodoState) {
    state.items.retain(|item| !item.done);
}

// ============================================================================
// UI Components
// ============================================================================

fn build_app() -> ElementBuilder {
    Stack::column()
        .gap(Gap::Lg)
        .children([
            Text::heading1("rwire Multi-State TodoMVC").build(),
            Text::body(
                "Two todo lists demonstrating different storage strategies with EventContext",
            )
            .muted()
            .build(),
            Stack::row()
                .gap(Gap::Lg)
                .children([build_memory_column(), build_persisted_column()])
                .build(),
        ])
        .build()
        .st([St::PLg])
}

fn build_memory_column() -> ElementBuilder {
    Card::new()
        .child(
            Stack::column()
                .gap(Gap::Md)
                .children([
                    Text::heading2("Memory State").build(),
                    Text::body_small("Server-side with text input, lost on disconnect")
                        .muted()
                        .build(),
                    // Input form for adding items
                    Stack::row()
                        .gap(Gap::Sm)
                        .children([
                            Input::text()
                                .id("memory-todo")
                                .placeholder("What needs to be done?")
                                .name("todo")
                                .on_input(update_memory_input_spec()),
                            Button::primary("Add").on_click(add_memory_item_spec()),
                        ])
                        .build(),
                    Stack::row()
                        .gap(Gap::Sm)
                        .children([
                            Button::secondary("Clear Done").on_click(clear_memory_completed_spec())
                        ])
                        .build(),
                    render_memory_items(),
                ])
                .build(),
        )
        .build()
}

fn build_persisted_column() -> ElementBuilder {
    Card::new()
        .child(
            Stack::column()
                .gap(Gap::Md)
                .children([
                    Text::heading2("Persisted State").build(),
                    Text::body_small("Memory-first with SQLite background sync")
                        .muted()
                        .build(),
                    // Input form for adding items - use Form element for submit handling
                    el(El::Form)
                        .st([rwire::St::DisplayFlex, rwire::St::FlexRow, rwire::St::GapSm])
                        .on(Ev::Submit, add_persisted_item_spec())
                        .append([
                            Input::text()
                                .id("persisted-todo")
                                .placeholder("What needs to be done?")
                                .name("todo")
                                .build(),
                            Button::primary("Add").build().attr("type", "submit"),
                        ]),
                    Stack::row()
                        .gap(Gap::Sm)
                        .children([Button::secondary("Clear Done")
                            .on_click(clear_persisted_completed_spec())])
                        .build(),
                    render_persisted_items(),
                ])
                .build(),
        )
        .build()
}

// ============================================================================
// Renderers
// ============================================================================

// NOTE: Nested renderers now have protocol-level support via the CREATE_SYNCED
// opcode (see libs/rwire/tests/nested_renderer.rs). This example still keeps
// renderers flat (siblings, not nested) for clarity and because it's the
// simplest pattern — not because nesting is unsupported.

// Memory todo - split into 3 sibling renderers (items list, count, empty state).

#[renderer]
fn render_memory_items(_state: &MemoryTodoState) -> ElementBuilder {
    // Container with items list and footer as siblings
    Stack::column()
        .gap(Gap::Sm)
        .children([render_memory_items_list(), render_memory_count()])
        .build()
}

#[renderer]
fn render_memory_items_list(state: &MemoryTodoState) -> ElementBuilder {
    if state.items.is_empty() {
        return Card::new()
            .padding(CardPadding::Md)
            .child(
                Text::body_small("No items - type above and click Add")
                    .muted()
                    .build(),
            )
            .build();
    }

    // Use iter_with_ref() for type-safe item references
    let items: Vec<ElementBuilder> = state
        .items
        .iter_with_ref()
        .map(|(item_ref, item)| {
            item_row(
                "memory",
                item_ref,
                &item.text,
                item.done,
                toggle_memory_item_spec(),
                delete_memory_item_spec(),
            )
        })
        .collect();

    Stack::column().gap(Gap::Xs).children(items).build()
}

/// One todo row: its done checkbox (labelled with the item's text, with an id
/// stable for its position in `list`) and its delete button.
fn item_row<T: 'static>(
    list: &str,
    item_ref: ItemRef<T>,
    text: &str,
    done: bool,
    toggle: HandlerSpec,
    delete: HandlerSpec,
) -> ElementBuilder {
    let mut checkbox = Checkbox::new()
        .id(format!("{list}-item-{}", item_ref.index()))
        .checked(done)
        .label(text.to_string())
        .build()
        .on_ref(Ev::Change, toggle, item_ref);
    if done {
        checkbox = checkbox.st([St::LineThrough, St::TextMuted]);
    }
    Stack::row()
        .gap(Gap::Sm)
        .align(rwire_components::StackAlign::Center)
        .justify(rwire_components::StackJustify::Between)
        .children([
            checkbox,
            Button::ghost("×")
                .size(ButtonSize::Sm)
                .build()
                .attr("aria-label", "Delete")
                .on_ref(Ev::Click, delete, item_ref),
        ])
        .build()
}

#[renderer]
fn render_memory_count(state: &MemoryTodoState) -> ElementBuilder {
    let count = state.items.iter().filter(|i| !i.done).count();
    let count_text = format!("{} item{} left", count, if count == 1 { "" } else { "s" });
    Text::caption(count_text).muted().build()
}

// Persisted todo - split into 3 renderers (same pattern)

#[renderer]
fn render_persisted_items(_state: &PersistedTodoState) -> ElementBuilder {
    Stack::column()
        .gap(Gap::Sm)
        .children([render_persisted_items_list(), render_persisted_count()])
        .build()
}

#[renderer]
fn render_persisted_items_list(state: &PersistedTodoState) -> ElementBuilder {
    if state.items.is_empty() {
        return Card::new()
            .padding(CardPadding::Md)
            .child(
                Text::body_small("No items - type above and click Add")
                    .muted()
                    .build(),
            )
            .build();
    }

    // Use iter_with_ref() for type-safe item references
    let items: Vec<ElementBuilder> = state
        .items
        .iter_with_ref()
        .map(|(item_ref, item)| {
            item_row(
                "persisted",
                item_ref,
                &item.text,
                item.done,
                toggle_persisted_item_spec(),
                delete_persisted_item_spec(),
            )
        })
        .collect();

    Stack::column().gap(Gap::Xs).children(items).build()
}

#[renderer]
fn render_persisted_count(state: &PersistedTodoState) -> ElementBuilder {
    let count = state.items.iter().filter(|i| !i.done).count();
    let count_text = format!("{} item{} left", count, if count == 1 { "" } else { "s" });
    Text::caption(count_text).muted().build()
}

// ============================================================================
// Main
// ============================================================================

#[theme]
fn todo_theme() -> Theme {
    Theme::light()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("rwire Server - Todo Combined Demo");
    println!("==================================");
    println!();
    println!("Demonstrating two storage types with EventContext and ItemRef:");
    println!("  - Memory:    Server-side with text input (session-scoped)");
    println!("  - Persisted: SQLite-backed, survives server restart");
    println!();
    println!("Persistence architecture (for persisted state):");
    println!("  - Instant handler execution (memory-only mutation)");
    println!("  - Background persistence task (non-blocking DB writes)");
    println!("  - Cross-tab synchronization (broadcast to other connections)");
    println!("  - Graceful shutdown (flush dirty state before exit)");
    println!();
    println!("Open http://127.0.0.1:9000 in your browser");
    println!();

    // Set up SQLite persistence
    let store = SqliteStore::new("./todo.db")?;

    // Register the PersistedTodoState type with load/save functions
    store.register(PersistableType {
        table_name: "todos",
        schema: PersistedTodoState::SCHEMA,
        type_id: TypeId::of::<PersistedTodoState>(),
        key_field: "session_id",
        load_fn: load_todo_state,
        save_fn: save_todo_state,
        default_fn: || Box::new(PersistedTodoState::default()),
    });

    // Ensure database schema exists
    store.ensure_schema()?;

    // Create child table for todo items (not auto-generated by macro)
    {
        let conn = store.connection();
        let conn = conn.lock().unwrap();
        conn.execute(
            "CREATE TABLE IF NOT EXISTS todos_items (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                parent_session_id TEXT NOT NULL,
                text TEXT NOT NULL,
                done INTEGER NOT NULL DEFAULT 0,
                FOREIGN KEY (parent_session_id) REFERENCES todos(session_id) ON DELETE CASCADE
            )",
            [],
        )?;
    }
    println!("SQLite database initialized: ./todo.db");

    // Build server with persistence support and styling
    let mut server = Server::bind("127.0.0.1:9000")?
        .persist_interval(Duration::from_millis(100))
        .root(build_app)
        .capsule_config(CapsuleConfig::new())
        .theme(todo_theme());

    // Get shared state for persist task and shutdown
    let shared = server.shared_state();

    // Hydrate state from database
    let hydrated = shared.hydrate(&store)?;
    if hydrated > 0 {
        println!(
            "Hydrated {} persisted state entries from database",
            hydrated
        );
    }

    // Spawn background persist task
    let persist_shared = Arc::clone(&shared);
    let persist_store = store.clone();
    tokio::spawn(async move {
        persist_task(persist_shared, persist_store).await;
    });

    // Run server (blocks until shutdown)
    // Note: For graceful shutdown with Ctrl+C, you would need signal handling
    // which requires additional setup. For now, state is persisted periodically.
    server.run().await
}

// Load function for PersistedTodoState
fn load_todo_state(
    conn: &rwire::rusqlite::Connection,
    session_id: &str,
) -> Result<Option<Box<dyn Any + Send + Sync>>, PersistError> {
    // Load main record
    let result: Result<String, _> = conn.query_row(
        "SELECT session_id FROM todos WHERE session_id = ?",
        [session_id],
        |row| row.get(0),
    );

    match result {
        Ok(_) => {
            // Load items from child table
            let mut stmt = conn.prepare(
                "SELECT text, done FROM todos_items WHERE parent_session_id = ? ORDER BY rowid",
            )?;
            let items: Vec<PersistedTodoItem> = stmt
                .query_map([session_id], |row| {
                    Ok(PersistedTodoItem {
                        text: row.get(0)?,
                        done: row.get::<_, i32>(1)? != 0,
                    })
                })?
                .filter_map(|r| r.ok())
                .collect();

            Ok(Some(Box::new(PersistedTodoState {
                session_id: session_id.to_string(),
                items,
            })))
        }
        Err(rwire::rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(PersistError::Sqlite(e)),
    }
}

// Save function for PersistedTodoState
fn save_todo_state(
    conn: &rwire::rusqlite::Connection,
    session_id: &str,
    state: &dyn Any,
) -> Result<(), PersistError> {
    let state = state
        .downcast_ref::<PersistedTodoState>()
        .ok_or(PersistError::TypeMismatch)?;

    // Upsert main record
    conn.execute(
        "INSERT INTO todos (session_id) VALUES (?1)
         ON CONFLICT(session_id) DO NOTHING",
        [session_id],
    )?;

    // Delete existing items and re-insert (simpler than diffing)
    conn.execute(
        "DELETE FROM todos_items WHERE parent_session_id = ?",
        [session_id],
    )?;

    // Insert current items
    let mut stmt = conn
        .prepare("INSERT INTO todos_items (parent_session_id, text, done) VALUES (?1, ?2, ?3)")?;
    for item in &state.items {
        stmt.execute(rwire::rusqlite::params![
            session_id,
            &item.text,
            item.done as i32
        ])?;
    }

    Ok(())
}

#[cfg(test)]
mod guideline_tests {
    use super::*;

    /// The class names in `html` that are not rwire style tokens (`u…`,
    /// `h…`, `b…`, `c…` followed by a digit): free CSS.
    fn free_classes(html: &str) -> Vec<String> {
        html.split("class=\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .flat_map(|list| list.split_whitespace())
            .filter(|c| {
                let mut chars = c.chars();
                !(matches!(chars.next(), Some('u' | 'h' | 'b' | 'c'))
                    && chars.next().is_some_and(|d| d.is_ascii_digit()))
            })
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn the_page_uses_style_tokens_only() {
        let html = build_app().to_static_html();
        assert!(free_classes(&html).is_empty(), "{:?}", free_classes(&html));
    }

    #[test]
    fn a_row_is_a_real_checkbox_styled_with_tokens_only() {
        let row = item_row(
            "memory",
            ItemRef::<MemoryTodoItem>::new(0),
            "Write the tests",
            true,
            toggle_memory_item_spec(),
            delete_memory_item_spec(),
        )
        .to_static_html();
        assert!(row.contains("type=\"checkbox\""), "{row}");
        assert!(row.contains("checked"), "{row}");
        assert!(free_classes(&row).is_empty(), "{:?}", free_classes(&row));
    }

    #[test]
    fn both_todo_inputs_have_a_stable_id() {
        let html = build_app().to_static_html();
        for id in ["memory-todo", "persisted-todo"] {
            assert!(html.contains(&format!(" id=\"{id}\"")), "{id}");
        }
    }
}
