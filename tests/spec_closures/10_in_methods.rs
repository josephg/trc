// SPEC 11.4. Closures in methods and trait methods, which capture `self` in all its forms or fields of it.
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

#[derive(Clone, Copy)]
struct Acc {
    n: i64,
    by: i64,
}
struct Nc {
    v: [i64; 3],
}
fn run<F: FnMut(i64)>(k: i64, mut f: F) {
    for i in 0..k {
        f(i);
    }
}
fn get<R, F: FnOnce() -> R>(f: F) -> R {
    f()
}
impl Acc {
    fn peek(&self, x: i64) -> i64 {
        let f = |y| self.n + y * self.by;
        f(x) + f(1)
    }
    fn add(&mut self, k: i64) -> i64 {
        run(k, |i| self.n += self.by * i);
        self.n
    }
    fn with(self, x: i64) -> i64 {
        get(move || self.n * x)
    }
    // One closure borrows a field, the rest of `self` is used beside it.
    fn split(&mut self) -> i64 {
        let by = &mut self.by;
        let mut f = |d| *by += d;
        self.n += 1;
        f(1);
        self.n += 1;
        f(2);
        self.n * 100 + self.by
    }
    fn chain(&mut self) -> &mut Acc {
        let mut f = || self.bump(2);
        f();
        f();
        self
    }
    fn bump(&mut self, d: i64) {
        self.n += d;
    }
    fn fresh() -> Self {
        let f = |n| Self { n, by: Self::BY };
        f(3)
    }
    const BY: i64 = 4;
}
impl Nc {
    fn last(self) -> i64 {
        let f = || self.into();
        get(f)[2]
    }
    fn into(self) -> [i64; 3] {
        self.v
    }
}
trait Visit {
    type Out;
    fn visit<F: FnMut(i64) -> bool>(&self, f: F);
    fn make(&self, n: i64) -> Self::Out;
    fn count(&self) -> i64 {
        let mut n = 0;
        self.visit(|_| {
            n += 1;
            true
        });
        n
    }
    fn find(&self, x: i64) -> i64 {
        let mut at = -1;
        let mut i = 0;
        self.visit(|y| {
            if x == y {
                at = i;
            }
            i += 1;
            at < 0
        });
        at
    }
    fn later(&self) -> Self::Out {
        let n = self.count();
        get(|| self.make(n))
    }
}
impl Visit for Nc {
    type Out = (i64, i64);
    fn visit<F: FnMut(i64) -> bool>(&self, mut f: F) {
        for i in 0..self.v.len() {
            if !f(self.v[i]) {
                return;
            }
        }
    }
    fn make(&self, n: i64) -> (i64, i64) {
        (n, self.v[0])
    }
}
impl Visit for i64 {
    type Out = i64;
    fn visit<F: FnMut(i64) -> bool>(&self, mut f: F) {
        let mut n = *self;
        while n > 0 && f(n % 10) {
            n /= 10;
        }
    }
    fn make(&self, n: i64) -> i64 {
        *self * n
    }
}
fn main() {
    let mut a = Acc { n: 1, by: 2 };
    p(a.peek(5));
    p(a.add(4));
    p(a.with(3));
    p(a.split());
    p(a.chain().n);
    p(a.n);
    p(Acc::fresh().peek(0));
    nl();
    let n = Nc { v: [7, 8, 9] };
    p(n.count());
    p(n.find(8));
    p(n.find(1));
    p(n.later().0 * 10 + n.later().1);
    p(n.last());
    p(90210i64.count());
    p(90210i64.find(2));
    p(31i64.later());
    nl();
}
