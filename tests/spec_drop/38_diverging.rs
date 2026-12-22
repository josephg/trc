// SPEC 11.5. `exit` in the middle of everything: no destructors.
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

extern "C" {
    fn exit(code: i32) -> !;
}
fn stop(d: &D) -> ! {
    let _l = D(9);
    p(d.0);
    nl();
    unsafe { exit(0) }
}
fn get(k: i64) -> D {
    let _g = D(1);
    let d = D(2);
    match k {
        0 => d,
        1 => {
            let _i = D(3);
            stop(&d)
        }
        _ => loop {
            let _j = D(4);
            return D(5);
        },
    }
}
fn never(k: i64) -> i64 {
    let a = D(6);
    let n: i64 = if k == 0 {
        a.0
    } else {
        return 7;
    };
    n + 1
}
fn main() {
    p(get(0).0);
    p(get(2).0);
    nl();
    p(never(0));
    p(never(1));
    nl();
    let _a = D(10);
    p(get(1).0);
}
