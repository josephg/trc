// Tier 1: traits, bounds, default methods, assoc types/consts, supertraits, generic traits, blanket impls.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}

trait Shape {
    const SIDES: i64;
    fn area(&self) -> i64;
    fn describe(&self) -> i64 {
        self.area() * 100 + Self::SIDES
    }
    fn unit() -> Self;
}

struct Sq(i64);
struct Tri {
    b: i64,
    h: i64,
}

impl Shape for Sq {
    const SIDES: i64 = 4;
    fn area(&self) -> i64 {
        self.0 * self.0
    }
    fn unit() -> Self {
        Sq(1)
    }
}
impl Shape for Tri {
    const SIDES: i64 = 3;
    fn area(&self) -> i64 {
        self.b * self.h / 2
    }
    fn describe(&self) -> i64 {
        -self.area()
    }
    fn unit() -> Tri {
        Tri { b: 2, h: 1 }
    }
}

fn total<A: Shape, B>(a: &A, b: &B) -> i64
where
    B: Shape,
{
    a.describe() + b.describe() + A::SIDES * B::SIDES + <A as Shape>::unit().area()
}

// Associated types and a hand-written iterator protocol.
enum Step<T> {
    Done,
    Yield(T),
}
trait Iter {
    type Item;
    fn next(&mut self) -> Step<Self::Item>;
}
struct Count {
    i: u32,
    n: u32,
}
impl Iter for Count {
    type Item = u32;
    fn next(&mut self) -> Step<u32> {
        if self.i == self.n {
            return Step::Done;
        }
        self.i += 1;
        Step::Yield(self.i - 1)
    }
}
struct Zip<A, B> {
    a: A,
    b: B,
}
impl<A: Iter, B: Iter> Iter for Zip<A, B> {
    type Item = (A::Item, B::Item);
    fn next(&mut self) -> Step<Self::Item> {
        match (self.a.next(), self.b.next()) {
            (Step::Yield(x), Step::Yield(y)) => Step::Yield((x, y)),
            _ => Step::Done,
        }
    }
}
fn sum_all<I>(mut it: I) -> i64
where
    I: Iter,
    I::Item: ToInt,
{
    let mut t = 0;
    while let Step::Yield(x) = it.next() {
        t += x.to_int();
    }
    t
}

// Implementations on primitives, references, tuples; supertrait; blanket impl.
trait ToInt {
    fn to_int(&self) -> i64;
}
impl ToInt for u32 {
    fn to_int(&self) -> i64 {
        *self as i64
    }
}
impl ToInt for bool {
    fn to_int(&self) -> i64 {
        if *self { 1000 } else { 0 }
    }
}
impl<'a, T: ToInt> ToInt for &'a T {
    fn to_int(&self) -> i64 {
        (**self).to_int() + 1
    }
}
impl<A: ToInt, B: ToInt> ToInt for (A, B) {
    fn to_int(&self) -> i64 {
        self.0.to_int() * 10 + self.1.to_int()
    }
}
trait Show: ToInt {
    fn show(&self) {
        p(self.to_int());
    }
}
impl<T: ToInt> Show for T {}

// Generic trait selected by its parameter.
trait Conv<T> {
    fn conv(self) -> T;
}
impl Conv<i64> for u8 {
    fn conv(self) -> i64 {
        self as i64 + 1
    }
}
impl Conv<bool> for u8 {
    fn conv(self) -> bool {
        self > 3
    }
}

// An inherent method wins over a trait method; only traits in scope are considered.
mod hidden {
    pub trait Loud {
        fn get(&self) -> i64;
        fn only(&self) -> i64 {
            5
        }
    }
    impl Loud for super::Sq {
        fn get(&self) -> i64 {
            111
        }
    }
}
impl Sq {
    fn get(&self) -> i64 {
        self.0
    }
}

fn main() {
    let s = Sq(5);
    let t = Tri { b: 4, h: 6 };
    p(s.describe());
    p(t.describe());
    p(total(&s, &t));
    p(total(&t, &t));
    nl();
    p(sum_all(Count { i: 0, n: 5 }));
    p(sum_all(Zip { a: Count { i: 1, n: 4 }, b: Zip { a: Count { i: 0, n: 9 }, b: Count { i: 5, n: 9 } } }));
    nl();
    7u32.show();
    (&7u32).show();
    (true, (&2u32, false)).show();
    let a: i64 = 5u8.conv();
    let b: bool = 5u8.conv();
    p(a);
    p(b as i64);
    nl();
    use_hidden(&s);
    p(s.get());
    p(hidden::Loud::get(&s));
    nl();
}

use hidden::Loud as _;
fn use_hidden(s: &Sq) {
    p(s.only());
}
