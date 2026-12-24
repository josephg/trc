// Futures and closures that hold each other: fine behind a pointer, also through a trait and with a generic `async fn`.
use std::future::Future;
use std::pin::{pin, Pin};
use std::task::{Context, Poll, Waker};
trait Recur { type Recur: Future<Output = u32>; fn recur(self) -> Self::Recur; }
async fn recur(t: impl Recur) -> u32 { t.recur().await + 1 }
struct Left(u32);
impl Recur for Left {
    type Recur = Pin<Box<dyn Future<Output = u32>>>;
    fn recur(self) -> Self::Recur { Box::pin(async move { if self.0 == 0 { 0 } else { recur(Left(self.0 - 1)).await } }) }
}
struct End;
impl Recur for End { type Recur = std::future::Ready<u32>; fn recur(self) -> Self::Recur { std::future::ready(10) } }
struct Twice<T>(T);
impl<T: Recur> Recur for Twice<T> { type Recur = T::Recur; fn recur(self) -> T::Recur { self.0.recur() } }
async fn nested(n: u32) -> u32 { recur(Twice(Twice(End))).await + recur(Left(n)).await + recur(Twice(Left(1))).await }
fn wrap<T: Copy>(x: T) -> impl Fn() -> T + Copy { move || x }
fn run<F: Future>(f: F) -> F::Output {
    let mut f = pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { Poll::Ready(x) => x, Poll::Pending => panic!() }
}
fn main() {
    println!("{} {}", run(nested(5)), wrap(wrap(wrap(3)))()()());
}
