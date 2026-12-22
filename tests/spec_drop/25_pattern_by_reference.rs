// SPEC 11.5. Patterns that bind references move nothing.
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

enum E {
    A(D, D),
    C(D),
    N,
}
struct S {
    a: D,
    e: E,
}
fn sum(e: &E) -> i64 {
    match e {
        E::A(a, b) => a.0 + b.0,
        E::C(d) => d.0,
        E::N => 0,
    }
}
fn bump(e: &mut E) {
    match e {
        E::A(_, b) => *b = D(b.0 + 100),
        E::C(d) => {
            d.0 += 100;
        }
        E::N => *e = E::C(D(1)),
    }
}
fn mixed(s: S) -> i64 {
    match s {
        S { ref a, e: E::A(ref x, _) } => a.0 + x.0,
        S { a, e: E::C(_) } => a.0,
        S { ref e, .. } => sum(e),
    }
}
fn main() {
    let mut e = E::A(D(1), D(2));
    p(sum(&e));
    bump(&mut e);
    put(b'.');
    p(sum(&e));
    match e {
        E::A(ref a, ref mut b) => {
            b.0 += a.0;
            p(b.0);
        }
        _ => {}
    }
    put(b'.');
    match &e {
        E::A(a, _) => p(a.0),
        _ => {}
    }
    if let E::A(a, _) = &mut e {
        *a = D(5);
    }
    e = E::N;
    bump(&mut e);
    bump(&mut e);
    p(sum(&e));
    nl();
    p(mixed(S { a: D(10), e: E::A(D(11), D(12)) }));
    put(b';');
    p(mixed(S { a: D(13), e: E::C(D(14)) }));
    put(b';');
    p(mixed(S { a: D(15), e: E::N }));
    nl();
    let t = (D(20), E::C(D(21)));
    let (ref x, ref y) = t;
    p(x.0 + sum(y));
    let (d, _) = &t;
    p(d.0);
    // Destructuring a reference inside a temporary.
    if let (E::C(d), 1) = (&t.1, 1) {
        p(d.0);
    }
    put(b'.');
    nl();
    let mut v = [E::N, E::C(D(30)), E::A(D(31), D(32))];
    for i in 0..3 {
        if let E::C(d) = &mut v[i] {
            *d = D(33);
        }
        bump(&mut v[i]);
        put(b',');
    }
    nl();
}
