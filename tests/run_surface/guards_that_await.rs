// The guard of an arm rests, and then the next arms ask which variant is there.
use std::{future::Future, pin::pin, task::{Context, Poll, Waker}};
struct Once(bool); impl Future for Once { type Output = bool; fn poll(mut self: std::pin::Pin<&mut Self>, _: &mut Context) -> Poll<bool> { if self.0 { Poll::Ready(true) } else { self.0 = true; Poll::Pending } } }
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x } } }
async fn big(n: u8) -> bool { Once(false).await && n > 3 }
async fn guard(o: Result<u8, String>) -> u8 { match o { Ok(n) if big(n).await => 1, Err(ref e) if big(e.len() as u8).await => 2, Ok(n) => n + 10, Err(_) => 3 } }
async fn opt(o: Option<Box<u8>>) -> u8 { match o { Some(ref n) if big(**n).await => 1, None if big(9).await => 2, Some(n) => *n, None => 0 } }
#[derive(Clone, Copy)] enum E { A, B(u16), C { x: u64 } } async fn three(e: E) -> u64 { match e { E::A if big(1).await => 1, E::B(n) if big(n as u8).await => 2, E::C { x } if big(x as u8).await => 3, E::A => 4, E::B(n) => n as u64, E::C { x } => x } }
fn main() { for o in [Ok(5), Ok(1), Err("abcd".to_string()), Err("".to_string())] { print!("{} ", run(guard(o))); } for o in [None, Some(Box::new(9)), Some(Box::new(2))] { print!("{} ", run(opt(o))); }
  for e in [E::A, E::B(7), E::B(1), E::C { x: 8 }, E::C { x: 2 }] { print!("{} ", run(three(e))); } println!(); }
