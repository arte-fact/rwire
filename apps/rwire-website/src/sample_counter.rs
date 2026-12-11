use rwire::{el, El, ElementBuilder, Ev};
use rwire::{handler, renderer, Server, State};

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
    Server::bind("127.0.0.1:9000")?.root(root).run().await
}
