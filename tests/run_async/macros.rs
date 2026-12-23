// The macros of core with `.await` in their operands: what they compare is kept for the message, across blocks of the body.
use std::{fmt::Write, future::Future, pin::{pin, Pin}, task::{Context, Poll, Waker}};
struct Y<T>(u8, Option<T>); impl<T> Unpin for Y<T> {}
impl<T> Future for Y<T> { type Output = T; fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> { if self.0 == 0 { return Poll::Ready(self.1.take().unwrap()); } self.0 -= 1; println!("wait"); Poll::Pending } }
fn y<T>(n: u8, x: T) -> Y<T> { Y(n, Some(x)) }
async fn me() -> i32 { 41 }
fn bx() -> Pin<Box<dyn Future<Output = i32>>> { Box::pin(me()) }
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return x; } } }
async fn all(k: u8) -> i32 {
    assert_eq!(me().await, 41); assert_eq!(41, me().await, "no {}", k); assert_eq!(bx().await, y(k, 41).await); assert_eq!(std::future::ready(41).await, 41);
    assert_ne!(me().await, 40); assert_ne!(y(k, 1.5f32).await, y(0, 2.5).await, "{}", y(1, k).await);
    assert_eq!(y(k, 7u8).await, 7); assert_eq!(y(k, 1u128 << 90).await, 1 << 90); assert_eq!(y(k, 'x').await, 'x'); assert_eq!(y(k, true).await, y(1, true).await);
    assert_eq!(y(k, "ab").await, "ab"); assert_eq!(y(k, (1, [2u8; 3])).await, (1, [2; 3])); assert_eq!(y(k, Some(vec![1])).await, Some(vec![1])); assert_eq!([y(1, 3).await, 4], [3, y(k, 4).await]);
    assert!(me().await == 41 && matches!(y(k, Some(3)).await, Some(x) if x == 3)); debug_assert_eq!(y(k, 5).await, 5);
    let mut s = String::new(); write!(s, "{0:?} {1} {0:?}", y(1, Some(k)).await, me().await).unwrap(); println!("{s} {}", format!("{}{}", y(k, 'a').await, y(1, "b").await));
    dbg!(y(k, 6).await) + me().await
}
fn main() { for k in 0..3 { println!("{}", run(all(k))); } }
