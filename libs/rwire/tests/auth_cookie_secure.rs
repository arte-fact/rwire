//! The login cookie (`rwire_auth`) carries `Secure` when the client-facing
//! connection is HTTPS, exactly like the session cookie (#90): rwire serves plain
//! HTTP and learns the scheme from the TLS-terminating proxy's
//! `X-Forwarded-Proto: https`, or from `ServerConfig::secure_cookies`. Over plain
//! HTTP it stays off, or the browser would drop the cookie.

use rwire::{el, El, ElementBuilder, Server, ServerConfig};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const USER: &str = "admin";
const PASSWORD: &str = "secret";

fn page() -> ElementBuilder {
    el(El::Div).text("behind the gate")
}

/// A port the OS reports free (bind port 0, read it, release it).
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|addr| addr.port())
        .expect("a free local port")
}

async fn start_gated(secure_cookies: bool) -> (u16, tokio::task::JoinHandle<()>) {
    let port = free_port();
    let handle = tokio::spawn(async move {
        let _ = Server::bind(&format!("127.0.0.1:{port}"))
            .unwrap()
            .root(page)
            .config(ServerConfig {
                secure_cookies,
                ..ServerConfig::default()
            })
            .auth(USER, PASSWORD)
            .run()
            .await;
    });
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            return (port, handle);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the gated server on {port} never started");
}

/// Send one request and return the response head and body.
async fn send(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    let read =
        tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut response)).await;
    assert!(matches!(read, Ok(Ok(_))), "no answer: {read:?}");
    String::from_utf8_lossy(&response).into_owned()
}

fn login(forwarded: Option<&str>) -> String {
    let body = format!("username={USER}&password={PASSWORD}");
    let proto = forwarded
        .map(|p| format!("X-Forwarded-Proto: {p}\r\n"))
        .unwrap_or_default();
    format!(
        "POST /login HTTP/1.1\r\nHost: localhost\r\n{proto}\
         Content-Type: application/x-www-form-urlencoded\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

fn logout(forwarded: Option<&str>) -> String {
    let proto = forwarded
        .map(|p| format!("X-Forwarded-Proto: {p}\r\n"))
        .unwrap_or_default();
    format!("GET /logout HTTP/1.1\r\nHost: localhost\r\n{proto}\r\n")
}

/// The `Set-Cookie: rwire_auth=…` line of a response.
fn auth_cookie(response: &str) -> &str {
    response
        .lines()
        .find(|line| line.starts_with("Set-Cookie: rwire_auth="))
        .unwrap_or_else(|| panic!("no rwire_auth cookie in:\n{response}"))
}

#[tokio::test]
async fn behind_an_https_proxy_the_login_cookie_is_secure() {
    let (port, server) = start_gated(false).await;
    let response = send(port, &login(Some("https"))).await;
    assert!(auth_cookie(&response).contains("; Secure"), "{response}");
    server.abort();
}

#[tokio::test]
async fn over_plain_http_the_login_cookie_is_not_secure() {
    let (port, server) = start_gated(false).await;
    let response = send(port, &login(None)).await;
    assert!(!auth_cookie(&response).contains("Secure"), "{response}");
    let response = send(port, &login(Some("http"))).await;
    assert!(!auth_cookie(&response).contains("Secure"), "{response}");
    server.abort();
}

#[tokio::test]
async fn secure_cookies_forces_secure_on_the_login_cookie() {
    let (port, server) = start_gated(true).await;
    let response = send(port, &login(None)).await;
    assert!(auth_cookie(&response).contains("; Secure"), "{response}");
    server.abort();
}

#[tokio::test]
async fn the_logout_cookie_follows_the_same_rule() {
    let (port, server) = start_gated(false).await;
    let over_https = send(port, &logout(Some("https"))).await;
    assert!(
        auth_cookie(&over_https).contains("; Secure"),
        "{over_https}"
    );
    let over_http = send(port, &logout(None)).await;
    assert!(!auth_cookie(&over_http).contains("Secure"), "{over_http}");
    server.abort();
}
