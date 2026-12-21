// Panics: usize subtraction and multiplication overflow; the first one to execute wins.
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

fn area(w: usize, h: usize) -> usize {
    w * h - 1
}

fn main() {
    p(area(3, 4) as i64);
    p(area(1 << 31, 1 << 31) as i64);
    p(area(hide(1 << 32) as usize, 1 << 32) as i64);
    p(area(0, 1) as i64);
}
