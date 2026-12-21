// Panics: slice range start > end.
extern "C" {
    fn putchar(c: i32) -> i32;
}

fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn print_u64(n: u64) {
    if n >= 10 {
        print_u64(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn print_i64(n: i64) {
    if n < 0 {
        put(b'-');
        print_u64((n as u64).wrapping_neg());
    } else {
        print_u64(n as u64);
    }
}
// Prints `n` and a separating space.
fn p(n: i64) {
    print_i64(n);
    put(b' ');
}
fn nl() {
    put(b'\n');
}

// Hides constants from rustc's deny-by-default arithmetic lints.
fn hide(x: i64) -> i64 {
    x
}

fn cut(xs: &[i64], a: usize, b: usize) -> usize {
    (&xs[a..b]).len()
}

fn main() {
    let a = [1, 2, 3, 4];
    p(cut(&a, 1, 4) as i64);
    p(cut(&a, 4, 4) as i64);
    p(cut(&a, hide(3) as usize, 2) as i64);
}
