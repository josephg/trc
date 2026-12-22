// SPEC 11.4 and 8.3. Panics: overflow on a captured variable, in a closure called by a generic fn.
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

fn hide(x: i64) -> i64 {
    x
}
fn each<F: FnMut(u8)>(n: u8, mut f: F) {
    for i in 0..n {
        f(i);
    }
}
fn main() {
    let mut t = hide(200) as u8;
    each(20, |i| {
        p(t as i64);
        t += i * 3;
    });
    p(-1);
}
