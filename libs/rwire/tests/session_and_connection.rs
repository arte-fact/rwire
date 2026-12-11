//! Inside a handler, `ctx.session_id()` names the browser (the `rwire_sid`
//! cookie, shared by every tab) and `rwire::ext_socket::current_connection()`
//! names the page connection (one per tab). Two sockets with the same cookie:
//! one session, two connections.

use std::time::Duration;

use futures::{SinkExt, StreamExt};
use rwire::{el, handler, renderer, El, ElementBuilder, Ev, Server, State};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;

const ADDR: &str = "127.0.0.1:19231";
const SESSION: &str = "0123456789abcdef0123456789abcdef";

#[derive(State, Default)]
#[storage(memory)]
struct Who {
    seen: String,
}

#[handler]
fn who(me: &mut Who, ctx: &EventContext) {
    let session = ctx.session_id().unwrap_or("none").to_string();
    let connection = rwire::ext_socket::current_connection()
        .map(|c| format!("{}:{}", c.connection_id, c.session))
        .unwrap_or_else(|| "none".to_string());
    me.seen = format!("[session={session} connection={connection}]");
}

#[renderer]
fn seen(me: &Who) -> ElementBuilder {
    el(El::P).text(&me.seen)
}

fn app() -> ElementBuilder {
    el(El::Main).append([seen(), el(El::Button).text("who").on(Ev::Click, who_spec())])
}

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;

/// A page socket carrying the session cookie, as a second tab of the same
/// browser would.
async fn tab() -> Ws {
    for _ in 0..100 {
        let mut request = format!("ws://{ADDR}/").into_client_request().unwrap();
        request
            .headers_mut()
            .insert("Cookie", format!("rwire_sid={SESSION}").parse().unwrap());
        if let Ok((ws, _)) = tokio_tungstenite::connect_async(request).await {
            return ws;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the server never started");
}

fn click(handler_id: u32) -> Message {
    let mut frame = vec![0x00];
    rwire::protocol::varint::write_varint(&mut frame, handler_id);
    frame.extend_from_slice(&[Ev::Click.as_u8(), 0, 0]);
    Message::Binary(frame)
}

/// Clicks "who" and returns what the handler saw, `session=… connection=id:session`.
async fn ask(ws: &mut Ws) -> String {
    ws.send(click(who_spec().handler_id())).await.unwrap();
    let mut seen = String::new();
    let found = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = ws.next().await {
            if let Message::Binary(data) = message {
                seen.push_str(&String::from_utf8_lossy(&data));
                if let Some(start) = seen.find("[session=") {
                    if let Some(len) = seen[start..].find(']') {
                        return Some(seen[start + 1..start + len].to_string());
                    }
                }
            }
        }
        None
    })
    .await;
    found
        .ok()
        .flatten()
        .expect("the handler's answer never arrived")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_session_spans_tabs_a_connection_is_one_tab() {
    tokio::spawn(async {
        let _ = Server::bind(ADDR).unwrap().root(app).run().await;
    });
    let mut first = tab().await;
    let mut second = tab().await;

    let a = ask(&mut first).await;
    let b = ask(&mut second).await;

    // Both tabs report the browser's session…
    assert!(a.starts_with(&format!("session={SESSION} ")), "{a}");
    assert!(b.starts_with(&format!("session={SESSION} ")), "{b}");
    // …and a connection of their own, of that same session.
    let connection = |seen: &str| seen.split("connection=").nth(1).unwrap().to_string();
    let (ca, cb) = (connection(&a), connection(&b));
    assert!(ca.ends_with(&format!(":{SESSION}")), "{a}");
    assert!(cb.ends_with(&format!(":{SESSION}")), "{b}");
    assert_ne!(ca, cb, "two tabs, two connections");
}
