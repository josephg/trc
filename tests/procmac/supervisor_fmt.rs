//@ m.rs
extern crate proc_macro;
use proc_macro::TokenStream;
use std::sync::atomic::{AtomicU32, Ordering};
static N: AtomicU32 = AtomicU32::new(0);
/// The number of the call.
#[proc_macro] pub fn next(_: TokenStream) -> TokenStream { N.fetch_add(1, Ordering::Relaxed).to_string().parse().unwrap() }
/// `"{} text"` with the number of the call in it, as a format string.
#[proc_macro] pub fn form(_: TokenStream) -> TokenStream { format!("\"<{}:{{}}>\"", N.fetch_add(1, Ordering::Relaxed)).parse().unwrap() }
#[proc_macro_derive(Num)] pub fn num(i: TokenStream) -> TokenStream { let mut it = i.into_iter(); while let Some(t) = it.next() { if t.to_string() == "struct" { break; } } let n = it.next().unwrap(); format!("impl {n} {{ const NUM: u32 = {}; }}", N.fetch_add(1, Ordering::Relaxed)).parse().unwrap() }
//@ main.rs: m
use m::{next, form, Num}; use std::{fmt, future::Future, pin::pin, task::{Context, Poll, Waker}};
#[derive(Debug, Num)] struct A { x: i32 } #[derive(Num, Clone, Debug)] struct B;
macro_rules! two { ($($t:tt)*) => { println!("{} {} {}", next!(), format_args!("[{}|{}]", next!(), $($t)*), next!()) } }
impl fmt::Display for A { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "A{}-{:>w$}", next!(), self.x, w = next!()) } }
async fn g(k: u32) -> u32 { println!("in g {}", next!()); k + next!() }
fn main() {
    println!("{} {}", next!(), next!());
    println!("{:?} {} {}", A { x: next!() }, A::NUM, B::NUM);
    println!(form!(), next!());
    println!("{}", format_args!(form!(), format_args!(form!(), next!())));
    two!(next!()); two!({ const C: u32 = next!(); C });
    println!("{}", A { x: 5 });
    assert!(next!() > 0, "never {}", next!()); assert_eq!(next!() + 1, next!(), "in order {}", next!()); debug_assert!(true, "{}", next!());
    let v = { let c = || { print!("{},", next!()); next!() }; c() + c() }; println!("{v:03} {0} {0} {n}", next!(), n = next!());
    let mut f = pin!(async { let a = g(next!()).await; println!("a {a} {}", next!()); match a { x if x > next!() => next!(), _ => next!() } });
    if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { println!("{x} {}", next!()); }
    println!(concat!("{}", " end ", "{}"), next!(), stringify!(next!()));
}
