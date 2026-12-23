#![feature(tuple_trait, unsized_fn_params, fn_traits, unboxed_closures)]
struct D(i32); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct W<F: ?Sized>(Box<F>);
fn a<F: FnOnce(i32) -> i32>(w: W<F>) -> i32 { <F as FnOnce<(i32,)>>::call_once(*w.0, (1,)) }
fn b<F: FnOnce(i32) -> i32 + ?Sized>(w: Box<F>) -> i32 { <F as FnOnce<(i32,)>>::call_once(*w, (1,)) }
fn c<F: FnOnce(i32) -> i32 + ?Sized>(w: W<F>) -> i32 { <F as FnOnce<(i32,)>>::call_once(*w.0, (1,)) }
fn f(d: D) -> impl FnOnce(i32) -> i32 { move |x| { let e = &d; e.0 + x } }
fn g(d: D) -> impl FnOnce(i32) -> i32 { move |x| { let e = d; e.0 + x } }
fn main() {
    println!("{}", a(W(Box::new(f(D(1)))))); println!("{}", a(W(Box::new(g(D(2))))));
    println!("{}", b(Box::new(f(D(3))))); println!("{}", b(Box::new(g(D(4)))));
    println!("{}", c(W(Box::new(f(D(5)))))); println!("{}", c(W(Box::new(g(D(6))))));
    println!("{}", b(Box::new(f(D(7))) as Box<dyn FnOnce(i32) -> i32>)); println!("{}", c(W(Box::new(g(D(8))) as Box<dyn FnOnce(i32) -> i32>)));
}
