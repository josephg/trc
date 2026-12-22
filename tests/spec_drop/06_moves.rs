// SPEC 11.5. A moved value drops where it ends up, once.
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
struct W {
    s: S,
    t: (D, i64),
}
fn eat(_d: D) {
    put(b'e');
}
fn pass(d: D) -> D {
    put(b'>');
    d
}
fn wrap(a: D, b: D) -> S {
    let _g = D(90);
    S { a, b }
}
fn choose(c: bool, a: D, b: D) -> D {
    if c {
        a
    } else {
        b
    }
}
fn choose_early(c: bool, a: D, b: D) -> D {
    if c {
        return b;
    }
    a
}
fn chain(d: D, n: i64) -> D {
    if n == 0 {
        d
    } else {
        chain(d, n - 1)
    }
}
fn main() {
    let a = D(1);
    let b = a;
    let c = b;
    put(b'.');
    eat(c);
    nl();
    let r = pass(pass(D(2)));
    put(b'.');
    p(r.0);
    let s = wrap(r, D(3));
    put(b'.');
    let w = W { t: (D(4), 5), s };
    put(b'.');
    p(w.s.a.0);
    nl();
    let x = choose(true, D(10), D(11));
    let y = choose(false, D(12), D(13));
    let z = choose_early(true, D(14), D(15));
    let v = choose_early(false, D(16), D(17));
    nl();
    let arr = [x, y, z];
    let t = (v, arr);
    put(b'.');
    p(t.1[2].0);
    nl();
    {
        let u = t;
        p(u.0 .0);
    }
    put(b'.');
    nl();
    let k = chain(D(20), 5);
    p(k.0);
    {
        // The block's value is moved out of it.
        let m = {
            let i = D(21);
            let _j = D(22);
            i
        };
        p(m.0);
        let _n = if m.0 == 21 { m } else { D(23) };
        put(b'.');
    }
    nl();
}
