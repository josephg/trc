// tests/run_drop/operand_order.rs in edition 2024: a tail expression is the scope of its temporaries and of its own operands.
//@ main.rs:; --edition 2024
use std::{future::Future, pin::Pin, task::{Context, Poll, Waker}};
struct D(i32); impl Drop for D { fn drop(&mut self) { print!("{} ", self.0); } }
struct S { a: D, b: D }
impl D { fn m(self, _: D) -> bool { true } fn r(&self, _: D) -> bool { true } }
impl std::ops::Add for D { type Output = D; fn add(self, _: D) -> D { D(77) } }
fn c() -> bool { true } fn mk(n: i32) -> D { D(n) } fn g(_: &D, x: D) -> D { x }
fn two(_: D, _: D) -> bool { true }
struct Wait; impl Future for Wait { type Output = D; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<D> { Poll::Pending } }
fn wait(_: &D) -> Wait { Wait }
fn cancel(f: impl Future) { let mut f = Box::pin(f); assert!(f.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending()); }
fn call() -> bool { let _z = D(0); two(g(&D(1), D(2)), if c() { return false } else { D(3) }) }
fn tuple() -> (D, bool, D) { let _z = D(0); (mk(1), mk(2).r(D(3)), if c() { return (D(91), true, D(92)) } else { mk(5) }) }
fn fields() -> S { let _z = D(0); S { b: g(&D(1), D(2)), a: { if c() { return S { a: D(91), b: D(92) } } mk(3) } } }
fn array() -> [D; 3] { let _z = D(0); [g(&D(1), D(2)), g(&D(3), D(4)), if c() { return [D(91), D(92), D(93)] } else { mk(5) }] }
fn nested() -> bool { let _z = D(0); !two(g(&D(1), D(2)), if c() { return false } else { D(3) }) }
fn paren() -> bool { let _z = D(0); ((two(g(&D(1), D(2)), { if c() { return false } D(3) }))) }
fn block() -> bool { let _z = D(0); two(g(&D(1), D(2)), { let _y = D(4); two(g(&D(5), D(6)), if c() { return false } else { D(7) }); D(8) }) }
fn cond() -> bool { let _z = D(0); if two(g(&D(1), D(2)), if c() { return false } else { D(3) }) { true } else { false } }
fn method() -> bool { let _z = D(0); g(&D(1), D(2)).m(if c() { return false } else { D(3) }) }
fn operator() -> D { let _z = D(0); let x = mk(1) + { if c() { return D(9); } mk(2) }; x }
fn broken() { for i in 0..2 { let _x = D(i) + { if i == 1 { break } mk(8) }; } }
async fn a_call() -> bool { let _z = D(0); two(D(1), wait(&D(2)).await) }
async fn a_deep() -> bool { let _z = D(0); two(D(1), g(&D(3), wait(&D(2)).await)) }
async fn a_tuple() -> (D, D, D) { let _z = D(0); (g(&D(1), D(2)), D(3), wait(&D(4)).await) }
async fn a_stmt() { let _z = D(0); let _y = two(D(1), wait(&D(2)).await); }
pub fn all() {
    call(); println!("| call"); tuple(); println!("| tuple"); fields(); println!("| fields"); array(); println!("| array"); nested(); println!("| nested"); paren(); println!("| paren"); block(); println!("| block");
    cond(); println!("| cond"); method(); println!("| method"); operator(); println!("| operator"); broken(); println!("| broken");
    cancel(a_call()); println!("| a_call"); cancel(a_deep()); println!("| a_deep"); cancel(a_tuple()); println!("| a_tuple"); cancel(a_stmt()); println!("| a_stmt");
    cancel(async { let _z = D(0); two(D(1), wait(&D(2)).await) }); println!("| block"); cancel((async || two(D(1), wait(&D(2)).await))()); println!("| closure");
}
fn main() { all() }
//@ expected
2 1 0 | call
3 2 1 0 91 92 | tuple
2 1 0 91 92 | fields
4 3 2 1 0 91 92 93 | array
2 1 0 | nested
2 1 0 | paren
6 5 4 2 1 0 | block
2 1 0 | cond
2 1 0 | method
1 0 9 | operator
8 0 77 1 | broken
2 1 0 | a_call
2 3 1 0 | a_deep
4 3 2 1 0 | a_tuple
1 2 0 | a_stmt
2 1 0 | block
2 1 | closure
