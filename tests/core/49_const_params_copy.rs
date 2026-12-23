// A `const fn` may let go of parameters whose types are `Copy` by a bound, in arrays and structs too, also in a program where something needs drop.
// `impl Tr<A = X::B>` in a trait knows the bounds of the fn, also where some trait has bounds on its parameters.
struct D(i32);
impl Drop for D { fn drop(&mut self) { assert!(self.0 == 7); } }
#[derive(Copy, Clone)]
struct H<T: Copy>(T);
impl<T: Copy + FnOnce() -> i32> H<T> { const fn mk(self) -> fn() -> i32 { call::<T> } }
fn call<T: FnOnce() -> i32>() -> i32 { unsafe { std::mem::transmute_copy::<(), T>(&())() } }
fn seven() -> i32 { 7 }
const fn first<T: Copy>(t: [T; 2]) -> T { t[0] }
const fn pair<T>(t: (T, [H<T>; 1])) -> T where T: Copy { t.1[0].0 }
static F: fn() -> i32 = H(seven).mk();
const N: usize = first([3, 4]);
trait Bounded<T, U: Copy> { fn both(&self, t: T, u: U) -> U; }
impl<T> Bounded<T, u8> for D { fn both(&self, _: T, u: u8) -> u8 { u + self.0 as u8 } }
trait Bar { type Foo; fn foo(&self) -> Self::Foo; }
trait Baz { fn boom<X: Bar>(x: X) -> impl Bar<Foo = X::Foo>; }
struct Same<X>(X);
impl<X: Bar> Bar for Same<X> { type Foo = X::Foo; fn foo(&self) -> X::Foo { self.0.foo() } }
impl Baz for D { fn boom<X: Bar>(x: X) -> impl Bar<Foo = X::Foo> { Same(x) } }
impl Bar for D { type Foo = i32; fn foo(&self) -> i32 { self.0 } }
fn main() {
    let d = D(F());
    assert!([0u8; N].len() == 3 && pair((1, [H(5)])) == 5);
    assert!(d.both("x", 1) == 8);
    assert!(<D as Baz>::boom(d).foo() == 7);
}
