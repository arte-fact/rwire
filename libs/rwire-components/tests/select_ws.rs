//! `Select::on_change` over a real socket, not a hand-built `EventContext`:
//! the browser runtime resolves the inner `<select>` from the bubbled change
//! event and sends a text payload with the selected option's value
//! (`runtime/src/events.ts`), so this test fires exactly that frame at a
//! running server and asserts the handler received the value via `ctx.text()`
//! and that the re-render came back over the same socket.

use std::sync::{mpsc, OnceLock};
use std::time::Duration;

use futures::{SinkExt, StreamExt};
use rwire::{el, handler, renderer, El, ElementBuilder, Ev, Server, State};
use rwire_components::Select;
use tokio_tungstenite::tungstenite::Message;

const ADDR: &str = "127.0.0.1:19086";

#[derive(State, Default)]
#[storage(memory)]
struct Pick {
    value: String,
}

/// What the handler actually received in its `EventContext`, captured verbatim.
static RECEIVED: OnceLock<mpsc::Sender<Option<String>>> = OnceLock::new();

#[handler]
fn pick(state: &mut Pick, ctx: &EventContext) {
    let value = ctx.text().map(str::to_string);
    if let Some(tx) = RECEIVED.get() {
        let _ = tx.send(value.clone());
    }
    if let Some(value) = value {
        state.value = value;
    }
}

#[renderer]
fn picked(state: &Pick) -> ElementBuilder {
    el(El::P).text(&format!("picked:{}", state.value))
}

fn app() -> ElementBuilder {
    el(El::Main).append([
        Select::new()
            .option("us", "United States")
            .option("ca", "Canada")
            .on_change(pick_spec()),
        picked(),
    ])
}

/// The client event frame, in the wire format `protocol/decoder.rs` parses:
/// `[0x00, handler_varint, event_type, target_ref, payload_len, payload…]`.
/// The target ref is the wrapper div's; the server dispatches by handler id.
fn change_event(handler_id: u32, payload: &[u8]) -> Message {
    let mut frame = vec![0x00];
    rwire::protocol::varint::write_varint(&mut frame, handler_id);
    frame.push(Ev::Change.as_u8());
    frame.push(0);
    rwire::protocol::varint::write_varint(&mut frame, payload.len() as u32);
    frame.extend_from_slice(payload);
    Message::Binary(frame)
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect() -> Ws {
    for _ in 0..100 {
        if let Ok((ws, _)) = tokio_tungstenite::connect_async(format!("ws://{ADDR}/")).await {
            return ws;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the server never started");
}

async fn wait_for(ws: &mut Ws, needle: &str) {
    let found = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = ws.next().await {
            if let Message::Binary(data) = message {
                if data.windows(needle.len()).any(|w| w == needle.as_bytes()) {
                    return true;
                }
            }
        }
        false
    })
    .await;
    assert_eq!(found, Ok(true), "{needle:?} never reached the client");
}

#[tokio::test]
async fn select_on_change_receives_the_selected_value_over_the_wire() {
    let (tx, rx) = mpsc::channel();
    RECEIVED.set(tx).unwrap();

    tokio::spawn(async {
        let _ = Server::bind(ADDR).unwrap().root(app).run().await;
    });

    let mut ws = connect().await;
    // The initial render carries the options, so the binding is registered.
    wait_for(&mut ws, "United States").await;

    // Exactly what `runtime/src/events.ts` sends for a change bubbling from the
    // inner <select> up to the wrapper div: a text payload with the selected
    // option's value.
    ws.send(change_event(
        pick_spec().handler_id(),
        br#"{"t":"text","v":"ca"}"#,
    ))
    .await
    .unwrap();

    // The handler got the value through its EventContext.
    let received = tokio::task::spawn_blocking(move || rx.recv_timeout(Duration::from_secs(5)))
        .await
        .expect("the handler never ran");
    assert_eq!(
        received,
        Ok(Some("ca".to_string())),
        "ctx.text() in the handler must be the selected option's value"
    );

    // …and the state it wrote came back over the same socket.
    wait_for(&mut ws, "picked:ca").await;
}
