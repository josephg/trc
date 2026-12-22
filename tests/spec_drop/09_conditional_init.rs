// SPEC 11.5. `let x;`: only what was initialised drops, in the order of the declarations.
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
fn some(c: bool) {
    let x;
    let _y = D(2);
    if c {
        x = D(1);
        p(x.0);
    }
    put(b'.');
}
fn both(c: bool) -> i64 {
    let x;
    let y;
    if c {
        y = D(1);
        x = D(2);
    } else {
        x = D(3);
        y = D(4);
    }
    put(b'.');
    x.0 * 10 + y.0
}
fn arms(k: i64) {
    let a: D;
    let b: S;
    match k {
        0 => a = D(1),
        1 => b = S { a: D(2), b: D(3) },
        2 => {
            b = S { a: D(4), b: D(5) };
            a = b.a;
            p(a.0);
        }
        _ => {}
    }
    put(b'.');
}
fn early(k: i64) -> i64 {
    let x: D;
    let _g = D(9);
    if k == 0 {
        return 0;
    }
    x = D(k);
    if k == 1 {
        return 1;
    }
    x.0
}
fn looped(n: i64) {
    let last;
    let mut i = 0;
    loop {
        i += 1;
        let d = D(i);
        if i == n {
            last = d;
            break;
        }
    }
    put(b'.');
    p(last.0);
}
fn in_loop() {
    for i in 0..4 {
        let x;
        if i % 2 == 0 {
            x = D(i);
            if i == 2 {
                continue;
            }
            p(x.0);
        }
        put(b',');
    }
}
fn never(c: bool) {
    let _x: D;
    let _y: (D, D);
    if c {
        put(b'n');
    }
}
fn main() {
    some(true);
    some(false);
    nl();
    p(both(true));
    p(both(false));
    nl();
    for k in 0..4 {
        arms(k);
        put(b'|');
    }
    nl();
    for k in 0..3 {
        p(early(k));
    }
    nl();
    looped(1);
    looped(3);
    nl();
    in_loop();
    never(true);
    nl();
}
