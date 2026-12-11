//! A minimal rwire app (one button, one renderer) for `measure.mjs`: the
//! connection limits are raised so one machine can open thousands of sockets.

use rwire::config::ServerConfig;
use rwire::{el, handler, renderer, El, ElementBuilder, Ev, Server, State};

#[derive(State, Default)]
#[storage(memory)]
struct Counter {
    count: i32,
}

#[handler]
fn increment(state: &mut Counter) {
    state.count += 1;
}

#[renderer]
fn count(state: &Counter) -> ElementBuilder {
    el(El::Span).text(&state.count.to_string())
}

fn root() -> ElementBuilder {
    el(El::Div).append([
        el(El::Button).text("+").on(Ev::Click, increment_spec()),
        count(),
    ])
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:9050".to_string());
    Server::bind(&addr)?
        .root(root)
        .config(
            ServerConfig::default()
                .max_connections(50_000)
                .max_connections_per_ip(50_000),
        )
        .run()
        .await
}
