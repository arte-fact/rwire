//! Running-node session handlers: the Logs/Chat/Bench toggles, test-chat input
//! and send/clear, log refresh, and benchmark runs.

// Rust guideline compliant 2026-02-21

use super::{App, LlmNode, handler, launcher};

use crate::snapshot::ChatTurn;
use crate::ui::short_path;

/// Toggle the server-log block; pulls fresh logs when opening it.
#[handler]
pub fn toggle_logs(app: &mut App, ctx: &EventContext) {
    let Some(node_ref) = ctx.item_ref::<LlmNode>() else {
        return;
    };
    if let Some(node) = node_ref.get_mut(&mut app.nodes) {
        node.view.logs = !node.view.logs;
        if node.view.logs {
            node.log_tail = launcher::log_tail(node.id, 8192);
        }
    }
}

/// Toggle the test-chat block.
#[handler]
pub fn toggle_chat(app: &mut App, ctx: &EventContext) {
    if let Some(node_ref) = ctx.item_ref::<LlmNode>()
        && let Some(node) = node_ref.get_mut(&mut app.nodes)
    {
        node.view.chat = !node.view.chat;
    }
}

/// Reload a node's server-log tail.
#[handler]
pub fn refresh_logs(app: &mut App, ctx: &EventContext) {
    let Some(node_ref) = ctx.item_ref::<LlmNode>() else {
        return;
    };
    if let Some(node) = node_ref.get_mut(&mut app.nodes) {
        node.log_tail = launcher::log_tail(node.id, 8192);
    }
}

/// Update the test-chat prompt input.
#[handler]
pub fn update_chat_input(app: &mut App, ctx: &EventContext) {
    let Some(node_ref) = ctx.item_ref::<LlmNode>() else {
        return;
    };
    let Some(text) = ctx.text() else { return };
    if let Some(node) = node_ref.get_mut(&mut app.nodes) {
        node.chat_input = text.to_string();
    }
}

/// Append the prompt to the conversation and send the full history; the Send button reflects the
/// deferred request (spins until the reply lands, or shows the error), and the reply is appended
/// asynchronously.
#[handler]
pub fn send_chat(app: &mut App, ctx: &EventContext) {
    let Some(node_ref) = ctx.item_ref::<LlmNode>() else {
        return;
    };
    if let Some(node) = node_ref.get_mut(&mut app.nodes) {
        let prompt = node.chat_input.trim().to_string();
        if prompt.is_empty() || node.port == 0 {
            return;
        }
        node.chat_log.push(ChatTurn {
            role: "user".into(),
            content: prompt,
        });
        node.chat_input.clear();
        let messages: Vec<(String, String)> = node
            .chat_log
            .iter()
            .map(|t| (t.role.clone(), t.content.clone()))
            .collect();
        let model = short_path(&node.model).to_string();
        launcher::request_chat(node.id, node.port, model, messages, ctx.defer());
    }
}

/// Clear a node's test-chat conversation.
#[handler]
pub fn clear_chat(app: &mut App, ctx: &EventContext) {
    if let Some(node_ref) = ctx.item_ref::<LlmNode>()
        && let Some(node) = node_ref.get_mut(&mut app.nodes)
    {
        node.chat_log.clear();
        node.chat_input.clear();
    }
}

/// Toggle the benchmark block.
#[handler]
pub fn toggle_bench(app: &mut App, ctx: &EventContext) {
    if let Some(node_ref) = ctx.item_ref::<LlmNode>()
        && let Some(node) = node_ref.get_mut(&mut app.nodes)
    {
        node.view.bench = !node.view.bench;
    }
}

/// Start a pp/tg benchmark run; results stream in asynchronously and the Run button reflects the
/// deferred action (spins until the suite finishes).
#[handler]
pub fn run_bench(app: &mut App, ctx: &EventContext) {
    let Some(node_ref) = ctx.item_ref::<LlmNode>() else {
        return;
    };
    if let Some(node) = node_ref.get_mut(&mut app.nodes) {
        if node.port == 0 {
            return;
        }
        node.bench_results.clear();
        let (id, port) = (node.id, node.port);
        launcher::request_bench(id, port, ctx.defer());
    }
}
