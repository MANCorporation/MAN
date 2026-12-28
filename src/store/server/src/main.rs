//! satchel-store-server FOLDER OWNER_KEY [ADDRESS]
//!
//! Keeps the apps that wait for the owner, and the stars and feedback. It has no passwords and
//! no accounts: every message is signed, and only the owner's key can decide anything. It cannot
//! put an app into the store itself, because the list of apps is signed on the owner's computer.
//!
//! It listens only on this computer; nginx passes /store/api/ on and says in X-Store-From who
//! asks. That address is only counted in memory, never written down.
mod desk;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use desk::{Desk, No};
use std::sync::Arc;

struct App {
    desk: Desk,
    /// Uploads are held in memory while they are checked: few at a time.
    uploads: tokio::sync::Semaphore,
}

fn say(r: Result<Vec<u8>, No>, seconds: u32) -> Response {
    let (status, body) = match r {
        Ok(b) => (StatusCode::OK, b),
        Err(No(status, p)) => (StatusCode::from_u16(status).unwrap(), serde_json::json!({ "problem": p.message, "fix": p.fix }).to_string().into_bytes()),
    };
    let keep = if seconds > 0 && status == StatusCode::OK { format!("public, max-age={seconds}") } else { "no-store".into() };
    let kind = if body.first().is_some_and(|b| b"{[".contains(b)) || body.is_empty() { "application/json" } else { "application/octet-stream" };
    (status, [(header::CONTENT_TYPE, kind.to_owned()), (header::CACHE_CONTROL, keep), (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into())], body).into_response()
}

async fn work(app: Arc<App>, seconds: u32, f: impl FnOnce(&Desk) -> Result<Vec<u8>, No> + Send + 'static) -> Response {
    say(tokio::task::spawn_blocking(move || f(&app.desk)).await.unwrap_or_else(|_| Err(No::inside("the work stopped"))), seconds)
}

async fn message(State(app): State<Arc<App>>, Path(kind): Path<String>, headers: HeaderMap, body: Bytes) -> Response {
    let from = headers.get("x-store-from").and_then(|h| h.to_str().ok()).unwrap_or("").to_owned();
    if body.len() > 1 << 16 {
        return say(Err(No::bad("The message is too long.", "Write less.")), 0);
    }
    work(app, 0, move |d| d.message(&kind, &body, &from)).await
}

async fn publish(State(app): State<Arc<App>>, headers: HeaderMap, body: axum::body::Body) -> Response {
    let from = headers.get("x-store-from").and_then(|h| h.to_str().ok()).unwrap_or("").to_owned();
    // Asked before the upload is read: the one who may not send does not fill the memory.
    if let Err(no) = app.desk.may_send(&from) {
        return say(Err(no), 0);
    }
    let a = app.clone();
    let Ok(_turn) = a.uploads.acquire().await else { return say(Err(No::inside("closing")), 0) };
    match axum::body::to_bytes(body, satchel_store::MAX_UPLOAD as usize).await {
        Ok(b) => work(app, 0, move |d| d.publish(&b)).await,
        Err(_) => say(Err(No::bad("The app is too big, or the connection broke.", "Try again. An app may have 89 MB with its pictures.")), 0),
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(folder), Some(owner)) = (args.first(), args.get(1).and_then(|k| satchel_store::unhex::<32>(k))) else {
        eprintln!("satchel-store-server FOLDER OWNER_KEY [ADDRESS]");
        std::process::exit(2);
    };
    let desk = Desk::open(folder.as_ref(), owner).unwrap_or_else(|e| {
        eprintln!("{folder}: {e}");
        std::process::exit(1);
    });
    let app = Arc::new(App { desk, uploads: tokio::sync::Semaphore::new(2) });
    let routes = Router::new()
        .route("/store/api/hello", get(|| async { say(Ok(b"{\"store\":\"Satchel Store\",\"level\":1}".to_vec()), 0) }))
        .route("/store/api/stars", get(|State(a): State<Arc<App>>| work(a, 60, |d| d.stars())))
        .route("/store/api/feedback/{app}", get(|State(a): State<Arc<App>>, Path(id): Path<String>| work(a, 60, move |d| d.feedback(&id))))
        .route("/store/api/publish", post(publish).layer(DefaultBodyLimit::disable()))
        .route("/store/api/{kind}", post(message).layer(DefaultBodyLimit::max(1 << 17)))
        .with_state(app);
    let address = args.get(2).map_or("127.0.0.1:8790", String::as_str);
    let listener = tokio::net::TcpListener::bind(address).await.unwrap_or_else(|e| {
        eprintln!("{address}: {e}");
        std::process::exit(1);
    });
    println!("listening on {}", listener.local_addr().unwrap());
    let stop = async {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    };
    axum::serve(listener, routes).with_graceful_shutdown(stop).await.unwrap();
}
