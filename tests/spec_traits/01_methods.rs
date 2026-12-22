// SPEC 11.3. Required, provided and static methods; a provided method overridden or not, also when others call
// it.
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

trait Shape {
    fn new(n: i64) -> Self;
    fn area(&self) -> i64;
    fn grow(&mut self, by: i64);
    fn name() -> i64 {
        100
    }
    fn twice(&self) -> i64 {
        self.area() * 2
    }
    // Calls another provided method, a static one, and itself through a path.
    fn report(&self) -> i64 {
        self.twice() + Self::name() + Shape::area(self)
    }
    fn grow_twice(&mut self, by: i64) -> i64 {
        self.grow(by);
        Self::grow(self, by);
        self.area()
    }
    fn into_area(self) -> i64;
}
struct Sq(i64);
struct Line {
    len: i64,
}
impl Shape for Sq {
    fn new(n: i64) -> Self {
        Sq(n)
    }
    fn area(&self) -> i64 {
        self.0 * self.0
    }
    fn grow(&mut self, by: i64) {
        self.0 += by;
    }
    fn into_area(self) -> i64 {
        self.0 * 1000
    }
}
// The order of items in the impl is not that of the trait.
impl Shape for Line {
    fn into_area(self) -> i64 {
        self.len
    }
    fn twice(&self) -> i64 {
        -1
    }
    fn grow(&mut self, by: i64) {
        self.len -= by;
    }
    fn area(&self) -> i64 {
        self.len
    }
    fn name() -> i64 {
        200
    }
    fn new(n: i64) -> Line {
        Line { len: n }
    }
}
fn all<S: Shape>(n: i64) -> i64 {
    let mut s = S::new(n);
    let a = s.report();
    let b = s.grow_twice(3);
    p(a);
    p(b);
    p(S::name());
    s.into_area()
}
fn main() {
    p(all::<Sq>(4));
    p(all::<Line>(4));
    nl();
    let mut s = Sq::new(2);
    p(s.report());
    s.grow_twice(1);
    p(s.area());
    p(Sq::name());
    p(<Line as Shape>::name());
    let l: Line = Shape::new(9);
    p(l.twice());
    p(Shape::into_area(l));
    nl();
}
