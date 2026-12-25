// E0597
#![allow(warnings)]
fn some_fn<T>(_: T) {}
struct St<T>(T);
struct Br<T> { t: T }
enum En<T> { V(T), W { t: T }, N }
struct A<'a> { x: &'a u32 } impl<'a> A<'a> { fn new<'b, T>(x: &'a u32, y: T) -> Self { Self { x } } }
fn d() { let c = 66; En::V::<&'static u32>(&c); } //~ ERROR
fn main() {}
