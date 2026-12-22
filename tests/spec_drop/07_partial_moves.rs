// SPEC 11.5. Moves are tracked per field path; what was not moved drops with its variable.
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
}
struct W {
    s: S,
    t: (D, D),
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
struct Has {
    x: Own,
    y: D,
}
fn eat(_d: D) {}
fn s(n: i64) -> S {
    S { a: D(n), b: D(n + 1), n }
}
fn w(n: i64) -> W {
    W { s: s(n), t: (D(n + 2), D(n + 3)), d: D(n + 4) }
}
fn main() {
    {
        let v = s(1);
        let _x = D(9);
        eat(v.a);
        put(b'.');
        p(v.n);
        p(v.b.0);
    }
    nl();
    {
        let v = w(10);
        let u = v.s.b;
        eat(v.t.0);
        put(b'.');
        p(u.0 + v.s.a.0 + v.t.1 .0);
    }
    nl();
    {
        // All fields moved one by one.
        let v = s(20);
        let b = v.b;
        let a = v.a;
        p(a.0 - b.0);
    }
    nl();
    {
        // A field that was moved out can be set again.
        let mut v = s(30);
        eat(v.a);
        v.a = D(35);
        put(b'.');
        v.b = D(36);
        put(b'.');
        eat(v.a);
        v.a = D(37);
        let whole = v;
        put(b'.');
        p(whole.a.0);
    }
    nl();
    {
        let mut v = w(40);
        eat(v.s.a);
        eat(v.d);
        v.s = s(50);
        put(b'.');
        v.d = D(55);
        v.t = (D(56), D(57));
        put(b'.');
    }
    nl();
    {
        // A type with Drop moves as a whole.
        let h = Has { x: Own { n: 1, d: D(60) }, y: D(61) };
        let x = h.x;
        put(b'.');
        p(x.d.0 + h.y.0);
    }
    nl();
    {
        let t = (D(70), (D(71), D(72)), D(73));
        let (_, (a, _), c) = t;
        put(b'.');
        p(a.0 + c.0);
    }
    nl();
    // The rest of a struct after `..base`.
    let base = s(80);
    let v = S { a: D(85), n: 0, ..base };
    put(b'.');
    p(base.a.0);
    p(v.b.0);
    nl();
}
