// SPEC 11.5. Locals drop in reverse order of declaration, at the end of their block.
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

fn nested(n: i64) -> i64 {
    let _a = D(n);
    let _b = D(n + 1);
    {
        let _c = D(n + 2);
        put(b'[');
        {
            let _d = D(n + 3);
            put(b'(');
        }
        let _e = D(n + 4);
        put(b']');
    }
    let _f = D(n + 5);
    put(b'.');
    n + 6
}
fn unit() {
    let _a = D(1);
    put(b'u');
}
// The result is computed before anything drops.
fn result() -> i64 {
    let a = D(5);
    let b = D(6);
    a.0 * 10 + b.0
}
fn early(n: i64) -> i64 {
    let _a = D(20);
    if n == 0 {
        return 0;
    }
    let _b = D(21);
    if n == 1 {
        let _c = D(22);
        return n;
    }
    let _d = D(23);
    n
}
fn loops() {
    let _out = D(30);
    let mut i = 0;
    while i < 4 {
        i += 1;
        let _w = D(30 + i);
        if i == 1 {
            continue;
        }
        let _x = D(40 + i);
        if i == 3 {
            break;
        }
        put(b'w');
    }
    for j in 0..3 {
        let _f = D(50 + j);
        put(b'f');
    }
    loop {
        let _l = D(60);
        if i == 3 {
            break;
        }
    }
}
fn main() {
    p(nested(10));
    nl();
    unit();
    p(result());
    nl();
    p(early(0));
    p(early(1));
    p(early(2));
    nl();
    loops();
    nl();
    let _last = D(98);
    unsafe {
        let _in = D(97);
        put(b'!');
    }
    let _z = D(99);
    let x = {
        let t = D(70);
        t.0 + 1
    };
    p(x);
    nl();
}
