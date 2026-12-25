//! A small server and its client.
use http_body_util::{BodyExt, Empty, Full};
use hyper::{body::{Bytes, Incoming}, service::service_fn, Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use std::{collections::HashMap, convert::Infallible, sync::Arc};
use tokio::{net::{TcpListener, TcpStream}, sync::Mutex};

type Db = Arc<Mutex<HashMap<String, String>>>;
fn reply(code: StatusCode, text: String) -> Response<Full<Bytes>> {
    let mut r = Response::new(Full::new(Bytes::from(text)));
    *r.status_mut() = code;
    r
}
async fn with<T, R>(m: &Mutex<T>, f: impl FnOnce(&mut T) -> R) -> R {
    let mut g = m.lock().await;
    f(&mut g)
}
async fn handle(db: Db, req: Request<Incoming>) -> Result<Response<Full<Bytes>>, Infallible> {
    let key = req.uri().path().trim_start_matches('/').to_string();
    Ok(match *req.method() {
        Method::GET => match with(&db, |d| d.get(&key).cloned()).await { Some(v) => reply(StatusCode::OK, v), None => reply(StatusCode::NOT_FOUND, "none\n".into()) },
        Method::PUT => {
            let b = match req.into_body().collect().await { Ok(b) => b.to_bytes(), Err(_) => return Ok(reply(StatusCode::BAD_REQUEST, "bad\n".into())) };
            let v = String::from_utf8_lossy(&b).into_owned();
            with(&db, |d| d.insert(key, v)).await;
            reply(StatusCode::CREATED, "ok\n".into())
        }
        _ => reply(StatusCode::METHOD_NOT_ALLOWED, "no\n".into()),
    })
}
async fn get(addr: std::net::SocketAddr, path: &str) -> Result<String, Box<dyn std::error::Error + Send + Sync>> {
    let s = TcpStream::connect(addr).await?;
    let (mut tx, conn) = hyper::client::conn::http1::handshake(TokioIo::new(s)).await?;
    tokio::spawn(async move { let _ = conn.await; });
    let r = tx.send_request(Request::builder().uri(path).header("host", "x").body(Empty::<Bytes>::new())?).await?;
    let st = r.status();
    Ok(format!("{st} {}", String::from_utf8_lossy(&r.into_body().collect().await?.to_bytes())))
}
pub async fn ask() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let l = TcpListener::bind("127.0.0.1:0").await?;
    let addr = l.local_addr()?;
    let db: Db = Default::default();
    db.lock().await.insert("a".into(), "hello\n".into());
    tokio::spawn(async move {
        loop {
            let Ok((s, _)) = l.accept().await else { break };
            let db = db.clone();
            tokio::spawn(async move { let _ = hyper::server::conn::http1::Builder::new().serve_connection(TokioIo::new(s), service_fn(move |r| handle(db.clone(), r))).await; });
        }
    });
    print!("{}{}", get(addr, "/a").await?, get(addr, "/b").await?);
    Ok(())
}
