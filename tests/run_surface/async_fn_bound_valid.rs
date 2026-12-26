pub async fn gen<T: Clone, F: AsyncFnMut(T) -> R, R>(t: T, mut f: F) -> R { f(t.clone()).await; f(t).await }
pub async fn one<T>(f: impl AsyncFnOnce() -> T) -> T { f().await }
async fn a() -> (&'static str, i32) { let mut n = 0; gen("ab", async |s| { n += 1; (s, n) }).await }
async fn b() { let r: Result<i32, &str> = one(async || { let x: i32 = "12".parse().map_err(|_| "bad")?; Ok(x) }).await; let _ = r; }
async fn c<'a>(x: &'a str) -> &'a str { let s = String::new(); gen(&*s, async |_| x).await }
fn main() {}
