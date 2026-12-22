// SPEC 11.5. `if` and `while` conditions and match guards drop their temporaries before the body runs.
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

impl D {
    fn val(&self) -> i64 {
        self.0
    }
    fn is(&self, n: i64) -> bool {
        self.0 == n
    }
}
fn make(n: i64) -> D {
    p(n);
    D(n)
}
fn grade(n: i64) -> i64 {
    if make(n).val() > 5 {
        put(b'a');
        1
    } else if make(n + 1).is(3) {
        put(b'b');
        2
    } else {
        put(b'c');
        3
    }
}
fn main() {
    if make(1).is(1) {
        put(b'y');
    }
    put(b';');
    if make(2).is(1) {
        put(b'y');
    } else {
        put(b'n');
    }
    nl();
    p(grade(9));
    p(grade(2));
    p(grade(4));
    nl();
    let mut i = 0;
    while make(i).val() < 3 {
        let _b = D(10 + i);
        i += 1;
        put(b'w');
    }
    nl();
    // Both sides of && and ||.
    if make(20).is(20) && make(21).is(21) {
        put(b'&');
    }
    if make(22).is(0) && make(23).is(23) || make(24).is(24) {
        put(b'|');
    }
    let c = make(25).is(25) || make(26).is(26);
    put(b';');
    let e = make(27).is(27) && make(28).is(28);
    put(b';');
    p(c as i64 + e as i64);
    nl();
    if {
        let d = make(30);
        let _e = D(31);
        d.is(30)
    } {
        put(b'y');
    }
    nl();
    // The bounds of `for` are evaluated once.
    for k in make(1).val()..make(3).val() {
        put(b'f');
        p(k);
    }
    nl();
    while !make(40).is(40) {}
    let v = if make(41).is(41) { make(42) } else { make(43) };
    put(b';');
    p(v.0);
    nl();
}
