// What a fn of a trait returns may hold `Self`, as its `where` says that this has a size.
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
trait Connection {
    type Options;
    fn connect(url: &str) -> impl Future<Output = Result<Self, String>> + 'static
    where
        Self: Sized;
    fn all<'a>(options: &'a [Self::Options]) -> impl Iterator<Item = Option<Self>> + 'a
    where
        Self: Copy;
}
#[derive(Clone, Copy, Debug)]
struct Port(u16);
impl Connection for Port {
    type Options = u16;
    fn connect(url: &str) -> impl Future<Output = Result<Port, String>> + 'static {
        let port = url.parse().map(Port).map_err(|_| url.to_string());
        async move { port }
    }
    fn all<'a>(options: &'a [u16]) -> impl Iterator<Item = Option<Port>> + 'a {
        options.iter().map(|n| Some(Port(*n)))
    }
}
fn open<C: Connection>(url: &str) -> Result<C, String> {
    let mut future = pin!(C::connect(url));
    match future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(connection) => connection,
        Poll::Pending => Err("waits".into()),
    }
}
fn main() {
    println!("{:?} {:?}", open::<Port>("80"), open::<Port>("no"));
    println!("{}", Port::all(&[1, 2]).flatten().count());
}
