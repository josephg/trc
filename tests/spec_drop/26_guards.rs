// SPEC 11.5. A by-value binding is moved only when its guard has succeeded. A guard's temporaries drop before the arm.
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

enum M {
    Yes(D),
    Two(D, D),
    No,
}
impl D {
    fn is(&self, n: i64) -> bool {
        self.0 == n
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn say(b: bool, c: u8) -> bool {
    put(c);
    b
}
fn eat(_d: D) {
    put(b'e');
}
fn test(m: M) {
    match m {
        M::Yes(d) if d.0 > 10 => {
            put(b'a');
            p(d.0);
        }
        M::Yes(d) if say(d.0 > 5, b'g') => eat(d),
        M::Two(a, _) if a.is(1) => p(a.0),
        M::Two(_, b) if b.is(1) => p(b.0),
        M::Two(a, b) => p(a.0 * b.0),
        M::Yes(_) => put(b'y'),
        M::No => put(b'n'),
    }
    put(b';');
}
fn temporaries(k: i64) -> i64 {
    let _g = D(90);
    match k {
        0 if make(1).is(1) => {
            put(b'a');
            10
        }
        n if make(2).is(n) && make(3).is(3) => {
            put(b'b');
            20
        }
        _ if {
            let _l = D(50);
            make(k).is(5)
        } =>
        {
            put(b'c');
            30
        }
        _ => 40,
    }
}
fn leaving(k: i64) -> i64 {
    let x = D(60);
    for i in 0..3 {
        match M::Yes(D(i)) {
            M::Yes(_) if i == k => return x.0,
            M::Yes(d) if d.is(1) && k == 7 => break,
            M::Yes(d) => p(d.0),
            _ => {}
        }
        put(b',');
    }
    1
}
fn main() {
    test(M::Yes(D(11)));
    test(M::Yes(D(7)));
    test(M::Yes(D(3)));
    test(M::Two(D(1), D(2)));
    test(M::Two(D(2), D(1)));
    test(M::Two(D(2), D(3)));
    test(M::No);
    nl();
    for k in 0..6 {
        p(temporaries(k));
        put(b';');
    }
    nl();
    p(leaving(1));
    p(leaving(7));
    p(leaving(9));
    nl();
    // Temporaries of the scrutinee outlive those of the guard.
    match make(70).0 {
        n if make(71).is(n) => {}
        n if make(72).is(n + 2) => put(b'm'),
        _ => {}
    }
    nl();
}
