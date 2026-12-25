// What `async` blocks and closures take, and what they borrow: all of this is accepted by rustc 1.100.1.
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

type Boxed<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

fn run<T>(f: impl Future<Output = T>) -> T {
    let mut f = Box::pin(f);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(x) = f.as_mut().poll(&mut cx) { return x; }
    }
}
fn boxed<T>(f: impl Future<Output = T> + Send + 'static) -> Boxed<'static, T> { Box::pin(f) }

// With `move` it owns what it uses, also in another such block.
fn count(i: usize) -> impl Future<Output = usize> + Send + 'static {
    async move {
        if i == 0 { return 0; }
        boxed(async move { boxed(count(i - 1)).await + 1 }).await
    }
}
struct Client(String);
impl Client { fn len(&self) -> usize { self.0.len() } }
fn owned() -> impl Future<Output = usize> + Send {
    let client = Client("four".into());
    async move { match client.len() { 4 => count(client.len()).await, _ => 0 } }
}
trait Named {
    fn name(&self) -> String;
    fn later<'a>(&'a self, more: &'a str) -> Boxed<'a, String> where Self: Sync { Box::pin(async move { self.name() + more }) }
}
impl Named for Client { fn name(&self) -> String { self.0.clone() } }

// An `async` closure lends its future what it has captured, and gives it the parameters.
async fn twice(f: impl AsyncFn(String) -> usize) -> usize { f("a".into()).await + f("bcd".into()).await }
async fn closures<'a>(value: &'a i32) -> usize {
    let text = String::from("text");
    let f = async |s: String| { let r = &s; std::future::ready(()).await; r.len() + text.len() + *value as usize };
    let n = twice(&f).await;
    let g = async move |s: String| { let r = &s; std::future::ready(()).await; r.len() + text.len() };
    n + twice(g).await
}

// The parameter of the closure says that `'a` lives longer than the scope.
struct Scope<'s, 'e: 's>(std::sync::Mutex<Vec<Boxed<'s, i32>>>, std::marker::PhantomData<&'e ()>);
impl<'s, 'e: 's> Scope<'s, 'e> { fn spawn(&'s self, f: impl Future<Output = i32> + Send + 's) { self.0.lock().unwrap().push(Box::pin(f)); } }
fn scoped<'e, B>(_: B) where for<'s> B: AsyncFnOnce(&'s Scope<'s, 'e>) {}
fn spawns<'a>(value: &'a i32) { scoped(async |s: &Scope<'_, 'a>| s.spawn(async { *value })); }

fn main() {
    spawns(&1);
    println!("{} {}", run(count(3)), run(owned()));
    println!("{}", run(Client("x".into()).later("y")));
    println!("{}", run(closures(&1)));
}
