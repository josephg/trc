// SPEC 11.3 with 6.1. rustc accepts trait methods on integers whose type is still open, where 6.1 says that a method call
// needs the type: the method is found by its name, and the type is chosen at the end, `i32` if nothing else says so.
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

trait Tag {
    fn tag(&self) -> i64;
}
impl Tag for i32 {
    fn tag(&self) -> i64 {
        *self as i64 + 1000
    }
}
impl Tag for u8 {
    fn tag(&self) -> i64 {
        *self as i64
    }
}
// For one integer type only.
trait One {
    fn one(&self) -> i64;
}
impl One for u16 {
    fn one(&self) -> i64 {
        core::mem::size_of::<Self>() as i64
    }
}
fn show<T: Tag>(t: T) -> i64 {
    t.tag()
}
fn byte(b: u8) -> u8 {
    b
}
fn main() {
    p(5.tag());
    p(show(6));
    let a = 7;
    p(a.tag());
    // Fixed later.
    let b = 8;
    p(b.tag());
    byte(b);
    let c = 9;
    p(show(c));
    byte(c);
    p(10.one());
    nl();
}
