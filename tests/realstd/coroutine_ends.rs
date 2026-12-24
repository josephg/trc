// What a coroutine does when it is resumed after its end and after a panic, and what a panic drops.
#![feature(coroutines, coroutine_trait, stmt_expr_attributes)]
use std::{ops::Coroutine, panic::{catch_unwind, AssertUnwindSafe}, pin::Pin};
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
fn try_<G: Coroutine<u8, Yield = u8, Return = u8> + Unpin>(g: &mut G, x: u8) {
    match catch_unwind(AssertUnwindSafe(|| Pin::new(g).resume(x))) { Ok(r) => println!("{r:?}"), Err(e) => println!("{:?} {:?}", e.downcast_ref::<&str>(), e.downcast_ref::<String>()) }
}
fn main() {
    let mut g = #[coroutine] |x: u8| { let _a = D(x); let y = yield x; let _b = D(y); if y == 7 { panic!("seven {y}"); } y };
    try_(&mut g, 1); try_(&mut g, 2); try_(&mut g, 3); try_(&mut g, 4);
    let mut g = #[coroutine] |x: u8| { let _a = D(x); let y = yield x; let _b = D(y); if y == 7 { panic!("seven {y}"); } y };
    try_(&mut g, 1); try_(&mut g, 7); try_(&mut g, 3);
    println!("{}", std::mem::size_of_val(&g) < 16);
}
