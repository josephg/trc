//! Uses something of each crate, so that their macros and generic code are there too. What it prints is in expected.txt.
mod serve;
mod web;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Point { x: i32, y: Option<f64>, #[serde(default, rename = "n")] name: String }

#[serde_with::skip_serializing_none]
#[derive(Serialize, Deserialize)]
struct Sparse { a: Option<u8>, b: Option<u8> }

#[derive(clap::Parser)]
struct Options { #[arg(short, long, default_value_t = 3)] count: u32, files: Vec<String> }

#[derive(Debug, thiserror::Error)]
enum Problem { #[error("no {0} here")] Missing(&'static str), #[error(transparent)] Number(#[from] std::num::ParseIntError) }

#[derive(prost::Message)]
struct Wire { #[prost(uint32, tag = "1")] id: u32, #[prost(string, repeated, tag = "2")] words: Vec<String> }

#[derive(zerocopy::FromBytes, zerocopy::Immutable, zerocopy::KnownLayout, Debug)]
#[repr(C)]
struct Header { kind: u16, length: [u8; 2] }

#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
#[repr(C)]
struct Pair(u32, u32);

#[derive(strum::EnumIter, strum::Display, Debug)]
enum Colour { Red, #[strum(serialize = "blue-ish")] Blue }

#[derive(derive_more::Add, derive_more::Display, derive_more::From, Clone, Copy)]
struct Metres(u32);

#[derive(logos::Logos, Debug, PartialEq)]
#[logos(skip r"[ ]+")]
enum Token { #[regex("[0-9]+")] Number, #[token("+")] Plus }

#[async_trait::async_trait]
trait Ask { async fn ask(&self, n: u32) -> u32; }
#[async_trait::async_trait]
impl Ask for Metres { async fn ask(&self, n: u32) -> u32 { tokio::task::yield_now().await; self.0 * n } }

fn parse(s: &str) -> Result<u32, Problem> { if s.is_empty() { Err(Problem::Missing("number")) } else { Ok(s.parse()?) } }

fn text_and_data() -> anyhow::Result<()> {
    let p: Point = serde_json::from_str(r#"{"x": 3, "y": 1.5, "n": "a"}"#)?;
    println!("{p:?} {}", serde_json::to_string(&Sparse { a: None, b: Some(2) })?);
    println!("{}", toml::to_string(&p)?.replace('\n', "; "));
    println!("{}", quick_xml::se::to_string(&p)?);
    let o = <Options as clap::Parser>::try_parse_from(["x", "-c", "5", "one", "two"])?;
    println!("{} {:?}", o.count, o.files);
    println!("{} / {}", parse("").unwrap_err(), parse("x").unwrap_err());
    let item: syn::ItemFn = syn::parse_str("fn f<T: Clone>(a: &T) -> T { a.clone() }")?;
    println!("{} {}", item.sig.ident, item.sig.inputs.len());
    let w = Wire { id: 300, words: vec!["b".into()] };
    println!("{:?}", prost::Message::encode_to_vec(&w));
    println!("{}", regex::Regex::new(r"(\w+)@(\w+)")?.replace("me@home", "$2 of $1"));
    println!("{}", url::Url::parse("https://example.org/a/../b?q=1")?);
    println!("{} {}", chrono::NaiveDate::from_ymd_opt(2024, 2, 28).unwrap().succ_opt().unwrap(), uuid::Uuid::nil());
    println!("{}", time::macros::date!(2024 - 02 - 29).ordinal());
    println!("{}", "0.1".parse::<bigdecimal::BigDecimal>()? + "0.2".parse::<bigdecimal::BigDecimal>()?);
    Ok(())
}

fn small_things() {
    use itertools::Itertools;
    use rayon::prelude::*;
    use strum::IntoEnumIterator;
    println!("{:?}", <Header as zerocopy::FromBytes>::read_from_bytes(&[1, 0, 2, 3]).unwrap());
    println!("{:?}", bytemuck::bytes_of(&Pair(1, 2)));
    println!("{}", Colour::iter().join(","));
    println!("{}", Metres(2) + 3.into());
    println!("{:?}", <Token as logos::Logos>::lexer("1 + 22").map(|t| t.unwrap()).collect::<Vec<_>>());
    println!("{}", (0..1000u64).into_par_iter().map(|x| x * x).sum::<u64>());
    let m: indexmap::IndexMap<_, _> = ["b", "a"].iter().enumerate().map(|(i, k)| (*k, i)).collect();
    println!("{m:?}");
    let d = dashmap::DashMap::new();
    d.insert(1, "one");
    println!("{}", *d.get(&1).unwrap());
    let (s, r) = crossbeam::channel::bounded(1);
    crossbeam::scope(|x| { x.spawn(|_| s.send(7).unwrap()); println!("{}", r.recv().unwrap()); }).unwrap();
    println!("{}", *parking_lot::Mutex::new(4).lock());
    let mut g = <rand::rngs::StdRng as rand::SeedableRng>::seed_from_u64(1);
    println!("{}", (0..100).all(|_| (1..=6).contains(&rand::RngExt::random_range(&mut g, 1..=6))));
}

async fn on_the_runtime() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut b = [0; 4];
        stream.read_exact(&mut b).await.unwrap();
        stream.write_all(&b.map(|x| x + 1)).await.unwrap();
    });
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream.write_all(b"HAL9").await.unwrap();
    let mut said = String::new();
    stream.read_to_string(&mut said).await.unwrap();
    server.await.unwrap();
    println!("{said} {}", Metres(4).ask(5).await);
    let (a, b) = futures::join!(async { 1 }, tokio::time::timeout(std::time::Duration::from_millis(5), std::future::pending::<()>()));
    println!("{a} {}", b.is_err());
    let e = reqwest::Client::new().get("http://127.0.0.1:1/").send().await.unwrap_err();
    println!("{}", e.is_connect());
}

fn main() {
    tracing_subscriber::fmt().without_time().with_env_filter("info").with_writer(std::io::stdout).with_ansi(false).init();
    tracing::info!(answer = 42, "begins");
    text_and_data().unwrap();
    small_things();
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap().block_on(async { on_the_runtime().await; serve::ask().await.unwrap(); web::ask().await.unwrap(); });
    let counts = "a b a".split(' ').fold(HashMap::new(), |mut m, w| { *m.entry(w).or_insert(0) += 1; m });
    println!("{}", counts["a"]);
}
