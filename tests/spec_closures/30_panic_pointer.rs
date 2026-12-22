// SPEC 11.4 and 8.3. Panics: division by zero in a closure behind a fn pointer.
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
struct Task {
    run: fn(i64, i64) -> i64,
}
fn main() {
    let ts = [Task { run: |a, b| a % b }, Task { run: |a, b| a / b }];
    let mut d = hide(2);
    while d > -5 {
        for i in 0..ts.len() {
            p((ts[i].run)(17, d));
        }
        d -= 1;
    }
    p(-1);
}
