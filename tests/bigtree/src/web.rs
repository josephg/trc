//! Handlers, extractors, layers and state of axum, asked by reqwest.
use axum::{body::Body, extract::{Path, Query, Request, State}, http::{HeaderMap, StatusCode}, middleware::{self, Next}, response::{sse::{Event, Sse}, IntoResponse, Response}, routing::{get, post}, Json, Router};
use futures::{Stream, StreamExt};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, convert::Infallible, sync::Arc, time::Duration};
use tokio::sync::{broadcast, RwLock};

#[derive(Clone)] struct App { db: Arc<RwLock<HashMap<u64, Todo>>>, tx: broadcast::Sender<String> }
#[derive(Clone, Serialize, Deserialize, Debug)] struct Todo { id: u64, text: String, done: bool }
#[derive(Deserialize)] struct Page { from: Option<usize>, n: Option<usize> }
enum Fail { Missing(u64), Bad(&'static str) }
impl IntoResponse for Fail { fn into_response(self) -> Response { match self { Fail::Missing(i) => (StatusCode::NOT_FOUND, format!("no {i}")).into_response(), Fail::Bad(m) => (StatusCode::BAD_REQUEST, m).into_response() } } }

async fn list(State(app): State<App>, Query(p): Query<Page>) -> impl IntoResponse {
    let db = app.db.read().await;
    let mut l: Vec<_> = db.values().cloned().collect();
    l.sort_by_key(|t| t.id);
    Json(l.into_iter().skip(p.from.unwrap_or(0)).take(p.n.unwrap_or(10)).collect::<Vec<_>>())
}
async fn one(State(app): State<App>, Path(id): Path<u64>) -> Result<Json<Todo>, Fail> { app.db.read().await.get(&id).cloned().map(Json).ok_or(Fail::Missing(id)) }
async fn add(State(app): State<App>, Json(t): Json<Todo>) -> Result<(StatusCode, Json<Todo>), Fail> {
    if t.text.is_empty() { return Err(Fail::Bad("empty")); }
    app.db.write().await.insert(t.id, t.clone());
    let _ = app.tx.send(t.text.clone());
    Ok((StatusCode::CREATED, Json(t)))
}
async fn events(State(app): State<App>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = app.tx.subscribe();
    Sse::new(futures::stream::unfold(rx, |mut rx| async move { let m = rx.recv().await.ok()?; Some((Ok(Event::default().data(m)), rx)) })).keep_alive(Default::default())
}
async fn auth(headers: HeaderMap, req: Request, next: Next) -> Result<Response, StatusCode> {
    match headers.get("x-key").and_then(|v| v.to_str().ok()) { Some("k") => Ok(next.run(req).await), _ => Err(StatusCode::UNAUTHORIZED) }
}
fn app() -> Router {
    let (tx, _) = broadcast::channel(16);
    let app = App { db: Default::default(), tx };
    let extra = app.clone();
    Router::new().route("/todos", get(list).post(add)).route("/todos/{id}", get(one)).route("/events", get(events))
        .route("/count", get(move || { let e = extra.clone(); async move { e.db.read().await.len().to_string() } }))
        .route("/echo", post(|body: String| async move { body.to_uppercase() }))
        .route("/stream", get(|| async { Body::from_stream(futures::stream::iter(["a", "b"]).map(Ok::<_, Infallible>)) }))
        .layer(middleware::from_fn(auth))
        .layer(middleware::from_fn_with_state(app.clone(), |State(a): State<App>, r: Request, n: Next| async move { let k = a.db.read().await.len(); let mut r = n.run(r).await; r.headers_mut().insert("x-n", k.into()); r }))
        .with_state(app)
}
pub async fn ask() -> Result<(), Box<dyn std::error::Error>> {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let base = format!("http://{}", l.local_addr()?);
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(async move { axum::serve(l, app()).with_graceful_shutdown(async { stopped.await.ok(); }).await });
    let c = reqwest::Client::builder().timeout(Duration::from_secs(5)).build()?;
    println!("{}", c.get(format!("{base}/todos")).send().await?.status());
    for i in 0..3 { let r = c.post(format!("{base}/todos")).header("x-key", "k").json(&Todo { id: i, text: format!("t{i}"), done: false }).send().await?; println!("{} {:?}", r.status(), r.json::<Todo>().await?); }
    let get = |p: &str| { let q = c.get(format!("{base}{p}")).header("x-key", "k"); async move { let r = q.send().await?; Ok::<_, reqwest::Error>((r.status(), r.headers().get("x-n").cloned(), r.text().await?)) } };
    for p in ["/todos?from=1", "/todos/7", "/count", "/stream"] { println!("{:?}", get(p).await?); }
    let all = futures::future::join_all((0..3).map(|i| get(if i == 1 { "/count" } else { "/todos/1" }))).await;
    for r in all { println!("{:?}", r?.2); }
    drop(c); stop.send(()).ok(); server.await??;
    Ok(())
}
