// SPEC 11.3. The same method name in two traits, told apart by paths, bounds or the types they are for.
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

trait X {
    const K: i64 = 1;
    fn m(&self) -> i64;
    fn new() -> Self;
}
trait Y {
    const K: i64 = 2;
    fn m(&self) -> i64;
    fn new() -> Self;
}
struct S(i64);
struct OnlyY;
impl X for S {
    fn m(&self) -> i64 {
        self.0 + 10
    }
    fn new() -> S {
        S(1)
    }
}
impl Y for S {
    fn m(&self) -> i64 {
        self.0 + 20
    }
    fn new() -> S {
        S(2)
    }
}
impl Y for OnlyY {
    fn m(&self) -> i64 {
        30
    }
    fn new() -> OnlyY {
        OnlyY
    }
}
// Both bounds on one type.
fn both<T: X + Y>(t: &T) -> i64 {
    X::m(t) * 100 + Y::m(t) + <T as X>::K + <T as Y>::K
}
// One bound: no doubt, though both traits are in scope and `S` has both.
fn one<T: Y>(t: &T) -> i64 {
    t.m() + T::new().m()
}
// One bound each.
fn each<A: X, B: Y>(a: &A, b: &B) -> i64 {
    a.m() - b.m()
}
fn made<T: X + Y>() -> i64 {
    let a: T = X::new();
    let b = <T as Y>::new();
    <T as X>::m(&a) + <T as X>::m(&b)
}
trait Sub: X {
    fn m2(&self) -> i64 {
        self.m()
    }
}
impl Sub for S {}
fn main() {
    let s = S(3);
    p(X::m(&s));
    p(Y::m(&s));
    p(<S as X>::m(&s));
    p(<S as Y>::m(&s));
    // Only one of the two is implemented.
    p(OnlyY.m());
    p(<S as X>::new().0);
    p(<S as Y>::new().0);
    p(<OnlyY as Y>::new().m());
    nl();
    p(both(&s));
    p(one(&s));
    p(one(&OnlyY));
    p(each(&s, &OnlyY));
    p(made::<S>());
    p(s.m2());
    nl();
}
