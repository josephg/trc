// E0597
#![allow(warnings)]
fn some_fn<T>(_: T) {}
struct St<T>(T);
struct Br<T> { t: T }
enum En<T> { V(T), W { t: T }, N }
struct A<'a> { x: &'a u32 } impl<'a> A<'a> { fn new<'b, T>(x: &'a u32, y: T) -> Self { Self { x } } }
fn l() { let c = 66; let foo = Br { t: &c }; let Br::<&'static u32> { t } = foo; } //~ ERROR
fn main() {}
