// SPEC 11.3. Receivers and arguments are evaluated left to right; the receiver is borrowed when the call is
// made.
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

trait Log {
    fn say(&self, n: i64) -> i64;
    fn eat(self, a: i64, b: i64) -> i64;
    fn upd(&mut self, a: i64) -> i64;
}
struct S(i64);
impl Log for S {
    fn say(&self, n: i64) -> i64 {
        p(self.0 * 10 + n);
        n
    }
    fn eat(self, a: i64, b: i64) -> i64 {
        self.0 * 100 + a * 10 + b
    }
    fn upd(&mut self, a: i64) -> i64 {
        self.0 += a;
        self.0
    }
}
fn mk(n: i64) -> S {
    p(n);
    S(n)
}
fn go<T: Log>(t: T, u: &mut T, x: i64) -> i64 {
    // Two-phase borrow: `u` is read by the argument.
    let a = u.upd(u.say(x));
    t.eat(u.say(1), u.upd(a))
}
fn main() {
    p(mk(1).eat(mk(2).say(3), mk(4).say(5)));
    nl();
    p(Log::eat(mk(6), mk(7).say(8), 9));
    nl();
    let mut s = S(2);
    p(go(S(3), &mut s, 4));
    p(s.0);
    nl();
}
