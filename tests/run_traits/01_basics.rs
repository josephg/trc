// Definitions, impls, static methods, Self, calls on concrete types and through bounds.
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

trait Shape: Sized {
    fn area(&self) -> u64;
    fn grow(&mut self, by: u64);
    fn into_side(self) -> u64;
    fn unit() -> Self;
    fn pair(a: Self, b: Self) -> (Self, Self);
}
struct Sq(u64);
struct Rect {
    w: u64,
    h: u64,
    tag: u8,
}
#[derive(Clone, Copy)]
enum Level {
    Low = 3,
    High = 9,
}
impl Shape for Sq {
    fn area(&self) -> u64 {
        self.0 * self.0
    }
    fn grow(&mut self, by: u64) {
        self.0 += by;
    }
    fn into_side(self) -> u64 {
        self.0
    }
    fn unit() -> Self {
        Self(1)
    }
    fn pair(a: Self, b: Sq) -> (Self, Self) {
        (b, a)
    }
}
impl Shape for Rect {
    fn grow(&mut self, by: u64) {
        self.w += by;
        self.h += by;
    }
    fn area(&self) -> u64 {
        self.w * self.h + self.tag as u64
    }
    fn unit() -> Rect {
        Rect { w: 1, h: 1, tag: 0 }
    }
    fn into_side(self) -> u64 {
        self.w + self.h
    }
    fn pair(a: Self, b: Self) -> (Self, Self) {
        (Rect { w: b.w, h: a.h, tag: 1 }, Rect { w: a.w, h: b.h, tag: 2 })
    }
}
impl Shape for Level {
    fn area(&self) -> u64 {
        *self as u64
    }
    fn grow(&mut self, by: u64) {
        if by > 1 {
            *self = Level::High;
        }
    }
    fn into_side(self) -> u64 {
        match self {
            Level::Low => 1,
            Level::High => 2,
        }
    }
    fn unit() -> Self {
        Level::Low
    }
    fn pair(a: Self, b: Self) -> (Self, Self) {
        (b, a)
    }
}

fn describe<T: Shape>(t: &T) -> u64 {
    t.area() * 10 + 1
}
fn work<T: Shape>(mut t: T, k: u64) -> u64 {
    t.grow(k);
    let before = t.area();
    let (mut a, b) = T::pair(t, T::unit());
    a.grow(2);
    before * 1000 + a.area() * 10 + b.into_side()
}
fn mixed<A, B>(a: &mut A, b: B) -> u64
where
    A: Shape,
    B: Shape,
{
    a.grow(1);
    let u = <A as Shape>::unit();
    Shape::area(a) + b.area() * 100 + u.into_side() * 10_000
}
fn nested<T: Shape>(n: u64, t: T) -> u64 {
    if n == 0 {
        return t.into_side();
    }
    nested(n - 1, t) + describe(&T::unit())
}

fn main() {
    let mut s = Sq(5);
    let r = Rect { w: 3, h: 4, tag: 7 };
    line(s.area());
    line(r.area());
    s.grow(2);
    line(s.area());
    line(Level::High.area());
    line(describe(&s));
    line(describe(&r));
    line(describe(&Level::Low));
    line(work(Sq(2), 3));
    line(work(Rect { w: 2, h: 3, tag: 1 }, 3));
    line(work(Level::Low, 3));
    line(mixed(&mut s, r));
    line(mixed(&mut Level::Low, Sq(4)));
    line(nested(3, Sq(4)));
    line(Sq::unit().area() + Rect::unit().into_side());
    line(<Rect as Shape>::unit().area());
    let u: Sq = Shape::unit();
    line(Shape::into_side(u));
    let (a, b) = Shape::pair(Sq(8), Sq(9));
    line(a.0 * 10 + b.0);
    let k = <Level>::unit();
    line(Shape::area(&k));
}
