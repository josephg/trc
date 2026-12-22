// Impls that nearly overlap, structs with bounds, and types that only projections or later bounds decide.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn line(n: u64) {
    num(n);
    unsafe {
        putchar(10);
    }
}

trait Kind {
    fn kind(&self) -> u64;
}
trait Num: Copy {
    fn num(self) -> u64;
}
impl Num for u8 {
    fn num(self) -> u64 {
        self as u64
    }
}
impl Num for u32 {
    fn num(self) -> u64 {
        self as u64 + 100
    }
}
struct Plain(u64);
struct P<X, Y>(X, Y);
// `Plain`, `bool`, tuples and `P` are not `Num`, so none of these overlap.
impl<T: Num> Kind for T {
    fn kind(&self) -> u64 {
        self.num() + 1
    }
}
impl Kind for Plain {
    fn kind(&self) -> u64 {
        self.0 + 2
    }
}
impl Kind for bool {
    fn kind(&self) -> u64 {
        3
    }
}
impl<X: Kind> Kind for P<X, u8> {
    fn kind(&self) -> u64 {
        self.0.kind() + 4
    }
}
impl<X: Kind> Kind for P<X, u32> {
    fn kind(&self) -> u64 {
        self.0.kind() + 5
    }
}
impl<T: Kind> Kind for (T, T) {
    fn kind(&self) -> u64 {
        self.0.kind() * self.1.kind()
    }
}
impl<T: Kind> Kind for (T, T, bool) {
    fn kind(&self) -> u64 {
        6
    }
}
// Different arguments of the trait.
trait To<T> {
    fn to(&self) -> T;
}
impl<T: Num> To<u64> for T {
    fn to(&self) -> u64 {
        self.num()
    }
}
impl<T: Num> To<(T, u64)> for T {
    fn to(&self) -> (T, u64) {
        (*self, 9)
    }
}

trait Shape {
    type Unit: Num;
    const SIDES: usize;
    fn unit(&self) -> Self::Unit;
}
struct Sq(u8);
struct Tri(u32);
impl Shape for Sq {
    type Unit = u8;
    const SIDES: usize = 4;
    fn unit(&self) -> u8 {
        self.0
    }
}
impl Shape for Tri {
    type Unit = u32;
    const SIDES: usize = 3;
    fn unit(&self) -> Self::Unit {
        self.0
    }
}
struct Holder<S: Shape>
where
    S::Unit: Kind,
{
    s: S,
    u: S::Unit,
}
enum Either<A: Shape, B: Shape<Unit = A::Unit>> {
    L(A),
    R(B),
    U(A::Unit),
}
impl<S: Shape> Holder<S> {
    const TOTAL: usize = S::SIDES * 2;
    fn new(s: S) -> Self {
        let u = s.unit();
        Holder { s, u }
    }
    fn sum(&self) -> u64 {
        self.u.num() + self.u.kind() + self.s.unit().num() + Self::TOTAL as u64
    }
    fn swap<T: Shape>(self, t: T) -> (Holder<T>, S::Unit) {
        (Holder::new(t), self.u)
    }
}
fn units<A: Shape, B: Shape<Unit = A::Unit>>(e: Either<A, B>) -> A::Unit {
    match e {
        Either::L(a) => a.unit(),
        Either::R(b) => b.unit(),
        Either::U(u) => u,
    }
}
fn pick<S: Shape>(l: &[S], n: usize) -> S::Unit {
    let mut best = l[0].unit();
    let mut i = 1;
    while i < n {
        let u = l[i].unit();
        if u.num() > best.num() {
            best = u;
        }
        i += 1;
    }
    best
}
trait Make {
    type Out;
    fn make(n: u8) -> Self::Out;
}
impl Make for u8 {
    type Out = Plain;
    fn make(n: u8) -> Plain {
        Plain(n as u64)
    }
}
impl Make for bool {
    type Out = P<bool, u8>;
    fn make(n: u8) -> P<bool, u8> {
        P(n > 1, n)
    }
}
fn made<T: Make>(_: &T, n: u8) -> T::Out {
    T::make(n)
}
fn same<T>(_: &T, _: &T) {}

fn main() {
    line(1u8.kind());
    line(Plain(1).kind());
    line(P(true, 1u8).kind() * 100 + P(1u8, 1u32).kind());
    line((Plain(5), Plain(6)).kind());
    line((1u8, 2u8, true).kind());
    line((&&Plain(1)).kind() + (&mut 1u8).kind());
    let a: u64 = 5u8.to();
    let (b, c) = 6u32.to();
    line(a + (b as u32).num() + c);
    let h = Holder::new(Sq(3));
    line(h.sum());
    let (g, u) = h.swap(Tri(4));
    line(g.sum() * 10 + u as u64);
    line(Holder::<Sq>::TOTAL as u64);
    line(units(Either::<Sq, Sq>::L(Sq(1))) as u64);
    line(units(Either::<Tri, Tri>::R(Tri(2))) as u64);
    line(units::<Sq, Sq>(Either::U(7)) as u64);
    line(pick(&[Tri(1), Tri(9), Tri(3)], 3) as u64);
    // The type of `x`, and so of `m`, comes later.
    let x = 2;
    let m = made(&x, 8);
    same(&x, &1u8);
    line(m.0);
    let y = made(&true, 2);
    line(y.0 as u64 + y.1 as u64);
}
