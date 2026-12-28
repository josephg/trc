// E0716
// Temporaries that a `let` or a `match` keeps, and one that is dropped behind the variables of its block.
use std::pin::pin;
struct D<T>(T);
impl<T> Drop for D<T> { fn drop(&mut self) {} }
struct Foo(u8);
fn id<T>(x: T) -> T { x }
fn main() {}
fn no_name() { let _: &'static u8 = &id(1); } //~ ERROR
fn constant() { const C: D<u8> = D(1); let _: &'static D<u8> = &C; } //~ ERROR
fn by_ref<'a>() -> &'a u8 { let &Foo(ref x) = &id(Foo(3)); x } //~ ERROR
fn number() { let x = match Some(id(1)) { Some(ref m) => m, _ => &2 }; id(x); } //~ ERROR
fn pinned() { let s = D(1); let p = id(pin!(D(&s))); id(p); } //~ ERROR
fn block() { { let t = D(1); { D(&t) } }; } //~ ERROR
