// SPEC 11.4. Variables that are assigned or borrowed mutably are captured by unique reference: the variable
// changes.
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

struct S {
    a: i64,
    b: [i64; 3],
}
impl S {
    fn up(&mut self, n: i64) -> i64 {
        self.a += n;
        self.a
    }
    fn get(&self) -> i64 {
        self.a
    }
}
fn bump(x: &mut i64) {
    *x += 1;
}
fn addr(x: &mut i64) -> *mut i64 {
    x
}
fn times<F: FnMut()>(n: i64, mut f: F) {
    for _ in 0..n {
        f();
    }
}
fn through(x: &mut i64, s: &mut S) {
    // The reference itself is not mutable; the place behind it is what is captured.
    let mut f = |d: i64| {
        *x += d;
        s.a -= d;
        s.b[1] = *x;
    };
    f(5);
    f(6);
    *x *= 2;
}
fn main() {
    let mut n = 0i64;
    let mut inc = || n += 2;
    inc();
    inc();
    p(n);
    times(3, || n += 1);
    p(n);
    times(2, || bump(&mut n));
    p(n);
    let at = addr(&mut n);
    let mut f = || addr(&mut n);
    p((f() == at) as i64);
    nl();
    let mut s = S { a: 10, b: [1, 2, 3] };
    let mut up = |k: i64| s.up(k) + 1;
    p(up(1));
    p(up(2));
    p(s.get());
    let mut set = |i: usize, v: i64| {
        let old = s.b[i];
        s.b[i] = v;
        old
    };
    p(set(0, 7));
    p(set(0, 8));
    p(s.b[0]);
    let mut m = 1;
    through(&mut m, &mut s);
    p(m);
    p(s.a);
    p(s.b[1]);
    nl();
    // Read and written; replaced as a whole.
    let mut t = (1i64, 2i64);
    let mut turn = || {
        t = (t.1, t.0 + t.1);
        t.0
    };
    p(turn());
    p(turn());
    p(turn());
    p(t.0 * 10 + t.1);
    // The mutation is in one branch only.
    let mut hits = 0;
    let mut check = |x: i64| {
        if x > 3 {
            hits += 1;
            return true;
        }
        false
    };
    p(check(1) as i64 + check(4) as i64 + check(5) as i64);
    p(hits);
    // First assignment inside a block with a closure that is gone afterwards.
    let mut z = [0u8; 4];
    {
        let mut fill = |v: u8| {
            for i in 0..z.len() {
                z[i] = v + i as u8;
            }
        };
        fill(10);
        fill(20);
    }
    p(z[0] as i64 + z[3] as i64);
    nl();
}
