//! `ServerConfig::idle_timeout` closes an unresponsive peer (#89): after
//! `idle_timeout / 2` of silence the server sends a WebSocket Ping, and a
//! socket that has still sent nothing (not even the Pong browsers answer on
//! their own) by `idle_timeout` is closed. A live tab answers the Ping, so it
//! is never closed, however long its user stays idle.
//!
//! The timing logic is unit-tested with explicit instants (`Heartbeat` in
//! server.rs). These run over real sockets on real time, with a short timeout
//! and wide bounds (the 2 s floor): tokio's paused time jumps the clock while real socket I/O is
//! pending, so it cannot measure a TCP round trip.

use futures::StreamExt;
use rwire::{el, El, ElementBuilder, Server, ServerConfig};
use std::time::Duration;
use std::time::Instant;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// The floor (`MIN_IDLE_TIMEOUT`): the shortest timeout rwire uses.
const IDLE: Duration = Duration::from_secs(2);

fn page() -> ElementBuilder {
    el(El::P).text("hello")
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|addr| addr.port())
        .expect("a free local port")
}

async fn start() -> u16 {
    let port = free_port();
    tokio::spawn(async move {
        let _ = Server::bind(&format!("127.0.0.1:{port}"))
            .unwrap()
            .root(page)
            .config(ServerConfig {
                idle_timeout: IDLE,
                ..ServerConfig::default()
            })
            .run()
            .await;
    });
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return port;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the server on {port} never started");
}

#[tokio::test]
async fn a_peer_that_never_answers_is_closed_after_idle_timeout() {
    let port = start().await;
    // A raw WebSocket client that completes the handshake, then never sends a
    // byte: no route, no event, no Pong.
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream
        .write_all(
            b"GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\n\
              Connection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\
              Sec-WebSocket-Version: 13\r\n\r\n",
        )
        .await
        .unwrap();
    let silent_from = Instant::now();
    let mut received = Vec::new();
    let read = tokio::time::timeout(IDLE * 4, stream.read_to_end(&mut received)).await;
    assert!(read.is_ok(), "the server never closed the silent socket");
    let closed_after = silent_from.elapsed();
    assert!(
        closed_after >= IDLE && closed_after < IDLE * 2,
        "closed after {closed_after:?}, expected about {IDLE:?}"
    );
    assert!(
        received.windows(2).any(|w| w == [0x89, 0x00]),
        "a Ping was sent before closing"
    );
}

#[tokio::test]
async fn a_peer_that_answers_pings_stays_connected() {
    let port = start().await;
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://127.0.0.1:{port}/"))
        .await
        .unwrap();
    // Reading keeps answering the server's Pings (tungstenite replies on its
    // own); nothing else is sent, like an untouched tab.
    let watched = tokio::time::timeout(IDLE * 3, async {
        while let Some(frame) = ws.next().await {
            if frame.is_err() {
                return;
            }
        }
    })
    .await;
    assert!(
        watched.is_err(),
        "the server closed a peer that answers its Pings"
    );
}
