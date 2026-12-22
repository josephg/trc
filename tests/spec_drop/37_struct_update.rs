// SPEC 6.2 and 11.5. `..base` moves only the fields that the literal does not give.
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
    n: i64,
    t: (D, u8),
}
struct G<T> {
    x: T,
    y: T,
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn s(n: i64) -> S {
    S { a: make(n), b: make(n + 1), n, t: (make(n + 2), 1) }
}
fn main() {
    {
        let base = s(1);
        let v = S { b: make(9), ..base };
        put(b'.');
        p(v.a.0 + base.b.0);
    }
    nl();
    {
        // Of a temporary the replaced fields drop at the end of the statement.
        let v = S { t: (make(19), 2), a: make(18), ..s(10) };
        put(b'.');
        p(v.b.0);
    }
    nl();
    {
        let base = s(20);
        let v = S { a: D(28), b: D(29), t: (D(27), 0), ..base };
        put(b'.');
        p(base.a.0 + v.n);
    }
    nl();
    {
        let g = G { x: D(30), y: D(31) };
        let h = G { x: D(32), ..g };
        put(b'.');
        let h = G { ..h };
        put(b'.');
        p(h.y.0);
        p(g.x.0);
    }
    nl();
    {
        let mut v = s(40);
        v = S { a: make(48), ..v };
        put(b'.');
        v = S { n: 5, ..v };
        put(b'.');
        p(v.a.0);
    }
    nl();
}
