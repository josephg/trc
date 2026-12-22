// SPEC 11.3. Selection that has to wait: what fixes the type comes in a later statement.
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

trait Make {
    fn make(n: i64) -> Self;
}
trait Show {
    fn show(&self) -> i64;
}
trait Conv<T> {
    fn conv(&self) -> T;
}
struct P<T> {
    v: T,
    n: i64,
}
impl Make for i64 {
    fn make(n: i64) -> i64 {
        n
    }
}
impl Make for bool {
    fn make(n: i64) -> bool {
        n > 2
    }
}
impl<T: Make> Make for P<T> {
    fn make(n: i64) -> P<T> {
        P { v: T::make(n), n }
    }
}
impl Show for i64 {
    fn show(&self) -> i64 {
        *self
    }
}
impl Show for bool {
    fn show(&self) -> i64 {
        500 + *self as i64
    }
}
impl<T: Show> Show for P<T> {
    fn show(&self) -> i64 {
        self.v.show() * 10 + self.n
    }
}
impl Conv<i64> for i64 {
    fn conv(&self) -> i64 {
        *self + 1
    }
}
impl Conv<bool> for i64 {
    fn conv(&self) -> bool {
        *self == 3
    }
}
impl<T> P<T> {
    fn set(&mut self, t: T) {
        self.v = t;
    }
    fn get(self) -> T {
        self.v
    }
}
fn is(b: bool) -> i64 {
    b as i64 + 20
}
fn show<T: Show>(t: &T) -> i64 {
    t.show()
}
fn same<T>(_a: &T, _b: &T) {}
fn main() {
    // By an argument, an assignment, a field, a comparison, a condition.
    let a = Make::make(3);
    p(is(a));
    let mut b = Make::make(4);
    p(show(&b));
    b = 9i64;
    p(b);
    let c = Make::make(5);
    let d = P { v: c, n: 1 };
    let e: &P<bool> = &d;
    p(e.show());
    let f = 3i64.conv();
    if f {
        p(1);
    }
    let g = 3i64.conv();
    p(g);
    nl();
    // A method on a type with an open argument.
    let mut h = P::make(7);
    p(h.n);
    h.set(true);
    p(h.show());
    let mut i = P::make(8);
    let j = i.get();
    i = P { v: false, n: 2 };
    p(is(j));
    p(i.show());
    nl();
    // Through another variable, and out of a nested block.
    let k = Make::make(1);
    let l = P::make(2);
    same(&l.v, &k);
    p(l.get());
    p(k);
    let m = {
        let x = Make::make(6);
        x
    };
    p(is(m));
    let n = [Make::make(1), Make::make(3)];
    p(is(n[1]) + show::<bool>(&n[0]));
    let o;
    if hide(1) == 1 {
        o = Make::make(8);
    } else {
        o = 4i64;
    }
    p(o);
    nl();
}
fn hide(n: i64) -> i64 {
    n
}
