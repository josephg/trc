// SPEC 11.5. Of an enum only the fields of the active variant drop.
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
    Unit,
    One(D),
    Two(D, D),
    Named { b: D, a: D, n: i64 },
    Nested(Inner),
    Number(i64),
}
enum Inner {
    None,
    Some(D),
}
// An enum with its own Drop.
enum Loud {
    Quiet,
    Say(D),
    Both(D, Inner),
}
impl Drop for Loud {
    fn drop(&mut self) {
        match self {
            Loud::Quiet => put(b'q'),
            Loud::Say(d) => {
                put(b's');
                p(d.0);
            }
            Loud::Both(d, Inner::Some(e)) => {
                put(b'b');
                p(d.0 + e.0);
            }
            Loud::Both(_, _) => put(b'n'),
        }
    }
}
fn make(k: i64) -> E {
    match k {
        0 => E::Unit,
        1 => E::One(D(10)),
        2 => E::Two(D(20), D(21)),
        3 => E::Named { a: D(30), b: D(31), n: 5 },
        4 => E::Nested(Inner::Some(D(40))),
        5 => E::Nested(Inner::None),
        _ => E::Number(k),
    }
}
fn number(e: &E) -> i64 {
    match e {
        E::Unit => 0,
        E::One(d) => d.0,
        E::Two(a, b) => a.0 + b.0,
        E::Named { a, n, .. } => a.0 + *n,
        E::Nested(Inner::Some(d)) => d.0,
        E::Nested(Inner::None) => -1,
        E::Number(n) => *n,
    }
}
fn main() {
    for k in 0..7 {
        let e = make(k);
        put(b'.');
        p(number(&e));
    }
    nl();
    for k in 0..7 {
        make(k);
        put(b',');
    }
    nl();
    // Overwriting changes the variant.
    let mut e = make(0);
    for k in 1..8 {
        e = make(k % 7);
        put(b';');
    }
    p(number(&e));
    nl();
    {
        let _a = Loud::Quiet;
        let _b = Loud::Say(D(1));
        let _c = Loud::Both(D(2), Inner::Some(D(3)));
        let _d = Loud::Both(D(4), Inner::None);
    }
    nl();
    let all = [make(4), make(2), make(6), make(3)];
    p(all.len() as i64);
    nl();
}
