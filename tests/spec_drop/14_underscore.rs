// SPEC 11.5. `_` binds nothing: `let _ = value();` drops at once, `let _ = place;` does nothing.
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

struct S {
    a: D,
    b: D,
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn two(n: i64) -> S {
    S { a: D(n), b: D(n + 1) }
}
fn eat(_d: D) {
    put(b'e');
}
fn main() {
    let _ = make(1);
    let _x = make(2);
    let __ = make(3);
    make(4);
    put(b'.');
    nl();
    let d = make(5);
    let _ = d;
    put(b'.');
    let _ = d.0;
    let _: D = d;
    put(b'.');
    eat(d);
    nl();
    // Part of a value.
    let (_, y) = (make(6), make(7));
    put(b'.');
    let (_, _) = (make(8), make(9));
    put(b'.');
    let S { a, .. } = two(10);
    put(b'.');
    let S { a: _, b: _ } = two(12);
    put(b'.');
    p(a.0 + y.0);
    nl();
    // Part of a variable.
    let s = two(20);
    let S { a: _, b } = s;
    put(b'.');
    p(b.0);
    p(s.a.0);
    nl();
    // References to temporaries.
    let _ = &make(30);
    put(b'.');
    let _r = &make(31);
    put(b'.');
    let _ = (&make(32)).0;
    put(b'.');
    nl();
    // Of a match nothing is bound either.
    match make(40) {
        _ => put(b'm'),
    }
    put(b'.');
    let t = two(41);
    match t {
        _ => put(b'm'),
    }
    p(t.b.0);
    let _ = {
        let i = D(43);
        i
    };
    put(b'.');
    let _ = if s.a.0 == 20 { make(44) } else { D(45) };
    put(b'.');
    let _ = (make(46), 1).1;
    put(b'.');
    nl();
}
