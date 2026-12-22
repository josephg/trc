// SPEC 11.5 and 11.3. Trait methods with `self`, `&self` and owned arguments, static and through bounds.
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
// Prints its number when it is dropped.
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {
        put(b'~');
        p(self.0);
    }
}

trait Shape {
    fn area(&self) -> i64;
    fn grow(self, by: D) -> Self;
    fn done(self) -> i64;
    // Provided, with `self` by value.
    fn twice(self, a: D, b: D) -> Self
    where
        Self: Small + Sized,
    {
        self.grow(a).grow(b)
    }
}
trait Small: Shape + Sized {
    fn make(n: i64) -> Self;
}
struct Sq {
    d: D,
}
struct Own {
    n: i64,
    d: D,
}
impl Drop for Own {
    fn drop(&mut self) {
        put(b'O');
        p(self.n);
    }
}
impl Shape for Sq {
    fn area(&self) -> i64 {
        self.d.0
    }
    fn grow(self, by: D) -> Sq {
        Sq { d: D(self.d.0 + by.0) }
    }
    fn done(self) -> i64 {
        put(b'd');
        self.d.0
    }
}
impl Small for Sq {
    fn make(n: i64) -> Sq {
        Sq { d: D(n) }
    }
}
impl Shape for Own {
    fn area(&self) -> i64 {
        self.n * self.d.0
    }
    fn grow(mut self, by: D) -> Own {
        self.n += 1;
        self.d = by;
        self
    }
    fn done(self) -> i64 {
        self.n
    }
}
impl Small for Own {
    fn make(n: i64) -> Own {
        Own { n, d: D(n + 1) }
    }
}
// An owned primitive, a reference and a tuple.
impl Shape for i64 {
    fn area(&self) -> i64 {
        *self
    }
    fn grow(self, by: D) -> i64 {
        self + by.0
    }
    fn done(self) -> i64 {
        self
    }
}
impl<'a> Shape for &'a D {
    fn area(&self) -> i64 {
        self.0
    }
    fn grow(self, _: D) -> &'a D {
        self
    }
    fn done(self) -> i64 {
        put(b'&');
        self.0
    }
}
impl<A: Shape, B: Shape> Shape for (A, B) {
    fn area(&self) -> i64 {
        self.0.area() + self.1.area()
    }
    fn grow(self, by: D) -> (A, B) {
        (self.0.grow(by), self.1)
    }
    fn done(self) -> i64 {
        let b = self.1.done();
        put(b'/');
        self.0.done() * b
    }
}
fn run<S: Shape>(s: S) -> i64 {
    let s = s.grow(D(5));
    put(b'.');
    let a = s.area();
    a + s.done()
}
fn fresh<S: Small>(n: i64) -> S {
    let s = S::make(n);
    S::make(n + 1);
    put(b'.');
    s.twice(D(70), D(71))
}
fn main() {
    p(run(Sq { d: D(1) }));
    nl();
    p(run(Own { n: 2, d: D(3) }));
    nl();
    p(run(4i64));
    let d = D(6);
    p(run(&d));
    p((&d).done());
    nl();
    p(run((Sq { d: D(7) }, Own { n: 8, d: D(9) })));
    nl();
    p(fresh::<Sq>(10).area());
    nl();
    let o: Own = fresh(20);
    put(b'.');
    p(Shape::area(&o));
    p(<Own as Shape>::done(o));
    nl();
}
