// SPEC 11.4 and 8.3. Panics: index out of bounds of a captured slice, after the arguments were evaluated.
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
fn at<F: Fn(usize) -> i64>(f: F, i: usize) -> i64 {
    f(i)
}
fn main() {
    let a = [10, 20, 30, 40];
    let s = &a[1..3];
    let get = |i: usize| s[i];
    p(at(get, hide(0) as usize));
    p(at(&get, hide(1) as usize));
    let sum = |x: i64, y: i64| x + y;
    p(sum(
        {
            p(5);
            get(1)
        },
        {
            p(6);
            get(hide(2) as usize)
        },
    ));
    p(-1);
}
