// E0515
pub async fn gen<T: Clone, F: AsyncFnMut(T) -> R, R>(t: T, mut f: F) -> R { f(t.clone()).await; f(t).await }
pub async fn one<T>(f: impl AsyncFnOnce() -> T) -> T { f().await }
async fn d() -> &'static str { let s = String::from("a"); let r = gen(&*s, async |x| x).await; r } //~ E0515
fn main() {}
