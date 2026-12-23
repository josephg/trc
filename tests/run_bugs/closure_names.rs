// `type_name` of closures and futures: with all closures around them, and the arguments of the fn.
use std::{any::type_name_of_val as n, future::Future};
struct S; impl S { fn f(&self) { let a = || { let b = || { let c = |x: i32| x; println!("{}", n(&c)); }; println!("{}", n(&b)); b() }; println!("{}", n(&a)); a(); } }
struct G<T>(T); impl<T> G<T> { fn m<U>(&self, _: U) { let c = || 1; println!("{}", n(&c)); } }
trait Tr<A> { fn d(&self, _: A) { let c = || 1; println!("{}", n(&c)); } } impl Tr<u8> for S {}
fn g<T>(t: T) { let c = |x: T| async move { x }; println!("{}", n(&c)); println!("{}", n(&c(t))); }
async fn h() {}
fn main() {
    S.f(); g(1i32); g("a"); G(1u8).m(true); S.d(3); println!("{}", n(&h()));
    let a = async { let z = || 1; println!("{}", n(&z)); };
    println!("{}", n(&a));
    let _ = std::pin::pin!(a).poll(&mut std::task::Context::from_waker(std::task::Waker::noop()));
    let c = async || (); println!("{}", n(&c)); drop(c);
    { fn q() -> impl Fn() { || () } println!("{}", n(&q())); }
}
