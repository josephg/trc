// SPEC 11.3. Where-clauses on fns, methods, impls, structs, traits; on projections and on types without
// parameters.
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

trait Num {
    fn num(&self) -> i64;
}
trait Has {
    type T;
    fn get(&self) -> Self::T;
}
trait Pairs<A> {
    fn pair(&self, a: A) -> i64;
}
impl Num for i64 {
    fn num(&self) -> i64 {
        *self
    }
}
impl Num for bool {
    fn num(&self) -> i64 {
        *self as i64 * 7
    }
}
struct S<T>(T);
impl Has for S<i64> {
    type T = bool;
    fn get(&self) -> bool {
        self.0 > 0
    }
}
impl Has for S<bool> {
    type T = S<i64>;
    fn get(&self) -> S<i64> {
        S(self.0 as i64 + 1)
    }
}
struct Bounded<H>
where
    H: Has,
    H::T: Num,
{
    h: H,
    last: H::T,
}
impl<H> Bounded<H>
where
    H: Has,
    H::T: Num,
{
    fn sum(&self) -> i64 {
        self.h.get().num() + self.last.num()
    }
    // A clause of the method alone, on the parameter of the impl.
    fn pairs(&self, n: i64) -> i64
    where
        H: Pairs<i64>,
    {
        self.h.pair(n)
    }
}
impl Pairs<i64> for S<i64> {
    fn pair(&self, a: i64) -> i64 {
        self.0 * 10 + a
    }
}
trait Deep
where
    Self: Has,
{
    fn deep(&self) -> <Self::T as Has>::T
    where
        Self::T: Has,
    {
        self.get().get()
    }
}
impl<T> Deep for S<T> where S<T>: Has {}
// The clause is on a type that contains the parameter.
fn on_tuple<T>(t: T) -> i64
where
    (T, i64): Num,
    S<T>: Has,
{
    (t, 5).num()
}
impl<A: Num, B: Num> Num for (A, B) {
    fn num(&self) -> i64 {
        self.0.num() * 100 + self.1.num()
    }
}
fn on_ref<T>(t: &T) -> i64
where
    for_all::Id<T>: Num,
{
    for_all::Id(t as *const T).num()
}
mod for_all {
    pub struct Id<T>(pub *const T);
    impl<T: super::Num> super::Num for Id<T> {
        fn num(&self) -> i64 {
            unsafe { (*self.0).num() + 1 }
        }
    }
}
// Nothing to do with a parameter.
fn concrete() -> i64
where
    i64: Num,
    S<i64>: Has,
{
    S(3i64).0.num() + 4i64.num()
}
fn empty<T>(_t: T) -> i64
where
{
    1
}
fn main() {
    let b = Bounded { h: S(4i64), last: true };
    p(b.sum());
    p(b.pairs(6));
    nl();
    p(S(true).deep() as i64);
    p(on_tuple(true));
    p(on_tuple(3i64));
    p(on_ref(&8i64));
    p(concrete());
    p(empty('x'));
    nl();
}
