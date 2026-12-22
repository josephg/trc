// SPEC 11.3. Blanket impls, chains of them, on references, and beside impls for one type.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn digits(n: u64) {
    if n >= 10 {
        digits(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
// Prints `n` and a space.
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        digits((n as u64).wrapping_neg());
    } else {
        digits(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}

trait A {
    fn a(&self) -> i64;
}
trait B {
    fn b(&self) -> i64;
}
trait C {
    fn c(&self) -> i64;
    fn describe(&self) -> i64 {
        self.c() + 1
    }
}
trait D: C {
    fn d(&self) -> i64 {
        self.describe() * 2
    }
}
impl A for i64 {
    fn a(&self) -> i64 {
        *self
    }
}
impl A for bool {
    fn a(&self) -> i64 {
        5
    }
}
impl<T: A> B for T {
    fn b(&self) -> i64 {
        self.a() * 10
    }
}
impl<T: B> C for T {
    fn c(&self) -> i64 {
        self.b() + 3
    }
}
impl<T> D for T where T: C {}
// On references: as many levels as there are.
impl<'a, T: A> A for &'a T {
    fn a(&self) -> i64 {
        (**self).a() + 100
    }
}
struct Vec2<T> {
    x: T,
    y: T,
}
impl<T: A> A for Vec2<T> {
    fn a(&self) -> i64 {
        self.x.a() * self.y.a()
    }
}
// Without any bound.
trait Anything {
    fn size(&self) -> i64;
    fn me(self) -> Self;
}
impl<T> Anything for T {
    fn size(&self) -> i64 {
        core::mem::size_of::<T>() as i64
    }
    fn me(self) -> T {
        self
    }
}
fn through_d<T: D>(t: T) -> i64 {
    // `T: D` gives `C`; `B` is known for no `T`.
    t.d() + t.c()
}
fn through_a<T: A>(t: &T) -> i64 {
    // All of the chain follows from `A`.
    t.b() + t.c() + t.d() + through_d(t.a()) + (&t).a()
}
fn main() {
    p(4i64.b());
    p(4i64.c());
    p(4i64.d());
    p(true.d());
    p(through_d(6i64));
    p(through_d(&6i64));
    p(through_a(&6i64));
    nl();
    let v = Vec2 { x: 2i64, y: 3 };
    p(v.a());
    p(v.d());
    p(Vec2 { x: &v, y: &v }.a());
    p((&&v).a());
    nl();
    p(7u16.size());
    p((&7u16).me().size());
    p((1u32, 2u32).size());
    p(v.me().x);
    nl();
}
