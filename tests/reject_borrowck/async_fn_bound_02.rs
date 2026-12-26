// lifetime
pub async fn gen<T: Clone, F: AsyncFnMut(T) -> R, R>(t: T, mut f: F) -> R { f(t.clone()).await; f(t).await }
pub async fn one<T>(f: impl AsyncFnOnce() -> T) -> T { f().await }
async fn e<'a>(x: &'a str) -> &'static str { one(async || x).await } //~ ERROR
fn main() {}
