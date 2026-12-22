// SPEC 11.5. A pattern moves only what it binds; bindings drop at the end of the arm, the rest with its owner.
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
    B { x: D, y: (D, i64) },
    C(D),
    N,
}
struct S {
    a: D,
    e: E,
}
fn make(k: i64) -> E {
    match k {
        0 => E::A(D(1), D(2)),
        1 => E::B { x: D(3), y: (D(4), 5) },
        2 => E::C(D(6)),
        _ => E::N,
    }
}
fn eat(_d: D) {
    put(b'e');
}
fn whole(e: E) {
    match e {
        E::A(a, b) => {
            put(b'a');
            p(a.0 + b.0);
        }
        E::B { y: (d, n), x } => {
            put(b'b');
            p(x.0 + d.0 + n);
        }
        E::C(d) => eat(d),
        E::N => put(b'n'),
    }
    put(b';');
}
fn part(e: E) {
    match e {
        E::A(_, b) => p(b.0),
        E::B { x, .. } => p(x.0),
        E::C(_) => put(b'c'),
        E::N => put(b'n'),
    }
    put(b';');
}
// The same for a value that is not in a variable.
fn direct(k: i64) {
    match make(k) {
        E::A(a, _) => p(a.0),
        E::B { y: (_, n), x: _x } => p(n),
        E::C(_) => put(b'c'),
        E::N => put(b'n'),
    }
    put(b';');
}
fn bound(k: i64) -> i64 {
    match make(k) {
        e @ E::A(..) => {
            put(b'@');
            number(&e)
        }
        E::C(d) => {
            let e = E::C(d);
            put(b'@');
            number(&e)
        }
        other => number(&other),
    }
}
fn number(e: &E) -> i64 {
    match e {
        E::A(a, _) => a.0,
        E::B { x, .. } => x.0,
        E::C(d) => d.0,
        E::N => 0,
    }
}
fn or(k: i64) {
    match (make(k), D(7)) {
        (E::A(d, _) | E::C(d) | E::B { x: d, .. }, _) => p(d.0),
        (_, d) => p(d.0),
    }
    put(b';');
}
fn main() {
    for k in 0..4 {
        whole(make(k));
    }
    nl();
    for k in 0..4 {
        part(make(k));
    }
    nl();
    for k in 0..4 {
        direct(k);
    }
    nl();
    for k in 0..4 {
        p(bound(k));
    }
    nl();
    for k in 0..4 {
        or(k);
    }
    nl();
    // From a field of a variable, whose other fields stay.
    for k in 0..4 {
        let s = S { e: make(k), a: D(20) };
        if let E::A(x, _) = s.e {
            p(x.0);
        } else if let E::B { y, .. } = s.e {
            p(y.1);
        }
        put(b',');
        p(s.a.0);
    }
    nl();
    let ((a, _), c) = ((D(30), D(31)), D(32));
    put(b'.');
    p(a.0 + c.0);
    let t = ((D(33), D(34)), D(35));
    let ((_, b), _) = t;
    put(b'.');
    p(b.0 + t.1 .0);
    nl();
}
