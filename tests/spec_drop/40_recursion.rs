// SPEC 11.5. Drops in recursive fns; a Drop impl that makes and drops values itself.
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

struct Count {
    n: i64,
}
impl Drop for Count {
    fn drop(&mut self) {
        p(self.n);
        if self.n > 0 {
            // Another one, which drops at the end of this one's drop.
            let _c = Count { n: self.n - 1 };
            put(b'(');
        } else {
            put(b'0');
        }
        put(b')');
    }
}
struct Log<'a> {
    to: &'a mut i64,
    d: D,
}
impl<'a> Drop for Log<'a> {
    fn drop(&mut self) {
        *self.to = *self.to * 10 + self.d.0;
        self.d = D(self.d.0 + 50);
        put(b'L');
    }
}
fn down(n: i64, d: D) -> i64 {
    let _l = D(n);
    if n == 0 {
        return d.0;
    }
    down(n - 1, D(d.0 * 2)) + 1
}
fn even(n: i64) -> D {
    let g = D(100 + n);
    if n == 0 {
        g
    } else {
        odd(n - 1)
    }
}
fn odd(n: i64) -> D {
    let _g = D(200 + n);
    even(n - 1)
}
fn main() {
    {
        let _c = Count { n: 3 };
    }
    nl();
    let mut to = 0;
    {
        let _a = Log { to: &mut to, d: D(1) };
        put(b'.');
    }
    {
        Log { to: &mut to, d: D(2) };
    }
    p(to);
    nl();
    p(down(3, D(10)));
    nl();
    p(even(4).0);
    nl();
}
