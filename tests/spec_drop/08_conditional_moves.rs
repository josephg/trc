// SPEC 11.5. Whether a value was moved on the path taken is known only at run time.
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
fn eat(_d: D) {
    put(b'e');
}
fn one(c: bool) {
    let a = D(1);
    let _b = D(2);
    if c {
        eat(a);
    }
    put(b'.');
}
fn both(c: bool) {
    let a = D(1);
    let b = D(2);
    if c {
        eat(a);
    } else {
        eat(b);
    }
    put(b'.');
}
fn every(c: bool) {
    let a = D(1);
    if c {
        eat(a);
    } else {
        put(b'x');
        eat(a);
    }
    put(b'.');
}
fn field(c: i64) {
    let s = S { a: D(1), b: D(2) };
    if c == 1 {
        eat(s.b);
    } else if c == 2 {
        eat(s.a);
    } else if c == 3 {
        let t = s;
        p(t.a.0);
    }
    put(b'.');
}
fn arms(k: i64) {
    let a = D(1);
    let b = D(2);
    let c = D(3);
    match k {
        0 => eat(a),
        1 => {
            eat(b);
            eat(a);
        }
        2 | 3 => eat(c),
        _ => {}
    }
    put(b'.');
}
fn lazy(x: bool, y: bool) -> bool {
    let a = D(1);
    let b = D(2);
    let r = x && ate(a) || y && ate(b);
    put(b'.');
    r
}
fn ate(d: D) -> bool {
    d.0 == 1
}
fn out(c: bool) -> i64 {
    let a = D(1);
    let b = D(2);
    if c {
        eat(b);
        return a.0;
    }
    eat(a);
    b.0
}
fn deep(n: i64) {
    let a = D(1);
    if n > 0 {
        let b = D(2);
        if n > 1 {
            eat(a);
            if n > 2 {
                eat(b);
            }
        }
        put(b',');
    }
    put(b'.');
}
fn param(a: D, c: bool, b: D) {
    if c {
        eat(a);
    }
    p(b.0);
}
fn main() {
    one(true);
    one(false);
    nl();
    both(true);
    both(false);
    nl();
    every(true);
    every(false);
    nl();
    for i in 0..4 {
        field(i);
        put(b'|');
    }
    nl();
    for i in 0..5 {
        arms(i);
        put(b'|');
    }
    nl();
    lazy(false, false);
    lazy(false, true);
    lazy(true, false);
    lazy(true, true);
    nl();
    p(out(true));
    p(out(false));
    nl();
    for i in 0..4 {
        deep(i);
        put(b'|');
    }
    nl();
    param(D(5), true, D(6));
    param(D(7), false, D(8));
    nl();
}
