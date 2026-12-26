// lifetime
trait X<'a> { type F: FnOnce(&i32) -> &'a i32; fn m(&self) -> Self::F; }
trait Y { type F: Fn(&i32) -> &i32; fn m(&self) -> Self::F; }
trait G { type I<'a>; fn i(&self) -> Self::I<'_>; fn r<'l: 's, 's>(i: Self::I<'l>) -> Self::I<'s>; }
struct W<'a, A: G>(A::I<'a>);
trait Mi { type A; }
impl<T> Mi for T { type A = T; }
impl<'a, A: G> G for W<'a, A> { type I<'b> = (); fn i(&self) -> Self::I<'_> {} fn r<'l: 's, 's>(i: Self::I<'l>) -> Self::I<'s> { i } }
fn c<'a, T: X<'a>>(t: T) -> &'static i32 { t.m()(&0) } //~ ERROR
fn main() {}
