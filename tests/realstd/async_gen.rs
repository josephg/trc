// edition: 2024
#![feature(gen_blocks, async_iterator, iter_macro, yield_expr)]
use std::{async_iter::AsyncIterator, future::Future, iter::iter, pin::{pin, Pin}, task::{Context, Poll, Waker}};
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct Later(u8);
impl Future for Later { type Output = u8; fn poll(mut self: Pin<&mut Self>, _: &mut Context) -> Poll<u8> { if self.0 % 2 == 0 { Poll::Ready(self.0) } else { self.0 += 1; Poll::Pending } } }
async gen fn f(n: u8) -> String { let _d = D(1); for i in 0..n { let x = Later(i).await; let _e = D(10 + i); yield format!("{i} {x}"); } }
fn run(it: impl AsyncIterator<Item = String>, most: usize) { let mut it = pin!(it); let mut cx = Context::from_waker(Waker::noop()); for _ in 0..most { let r = it.as_mut().poll_next(&mut cx); println!("{r:?}"); if let Poll::Ready(None) = r { println!("{:?}", it.as_mut().poll_next(&mut cx)); break; } } }
fn many() -> impl Iterator<Item = usize> { gen { let s = String::from("abc"); let r = &s.len(); yield *r; let v = vec![1, 2]; for x in v { yield x; } } }
fn main() {
    run(f(4), 100);
    for n in 0..5 { println!("- {n}"); run(f(3), n); }
    run(async gen { yield "a".to_string(); Later(1).await; }, 9);
    println!("{:?}", many().chain(many()).rev_sum());
    let s = "foo".to_string();
    let g = iter! { |n: usize| { for c in s.chars().take(n) { yield c; } } };
    println!("{:?} {:?} {}", g(2).collect::<Vec<_>>(), g(9).count(), s);
    let h = iter! { move |a, b| { yield s.len(); yield a; yield b; } };
    println!("{:?}", h(1, 2).collect::<Vec<_>>());
}
trait R: Iterator<Item = usize> + Sized { fn rev_sum(self) -> usize { self.fold(0, |a, b| a * 3 + b) } }
impl<I: Iterator<Item = usize>> R for I {}
