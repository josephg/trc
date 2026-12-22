// SPEC 11.3. What can be the receiver: fields, elements, dereferences, results of calls, literals, blocks and
// projections.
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

trait Num {
    fn num(&self) -> i64;
    fn inc(&mut self) -> i64;
    fn take(self) -> i64;
}
#[derive(Clone, Copy)]
struct N(i64);
impl Num for N {
    fn num(&self) -> i64 {
        self.0
    }
    fn inc(&mut self) -> i64 {
        self.0 += 1;
        self.0
    }
    fn take(self) -> i64 {
        self.0 * 100
    }
}
struct Holder<T> {
    one: T,
    many: [T; 2],
    pair: (T, i64),
}
trait Src {
    type N: Num;
    fn src(&self) -> Self::N;
    fn by_ref(&self) -> &Self::N;
}
impl Src for Holder<N> {
    type N = N;
    fn src(&self) -> N {
        self.one
    }
    fn by_ref(&self) -> &N {
        &self.many[1]
    }
}
fn make(n: i64) -> N {
    N(n)
}
fn fields<T: Num>(h: &mut Holder<T>, i: usize) -> i64 {
    let a = h.one.inc() + h.many[i].inc() + h.pair.0.inc();
    a * 100 + h.one.num() + h.many[1 - i].num()
}
fn refs<T: Num>(a: &mut T, b: &&T) -> i64 {
    // Both the reference itself and what it refers to.
    let x = a.inc();
    let r = &mut *a;
    x * 100 + r.inc() * 10 + b.num()
}
fn proj<S: Src>(s: &S) -> i64 {
    let mut n = s.src();
    n.inc();
    n.num() * 1000 + s.by_ref().num() + s.src().take()
}
fn main() {
    let mut h = Holder { one: N(1), many: [N(2), N(3)], pair: (N(4), 0) };
    p(fields(&mut h, 0));
    p(fields(&mut h, 1));
    p(proj(&h));
    nl();
    let mut n = N(5);
    p(refs(&mut n, &&N(6)));
    p(n.num());
    let q = &mut n as *mut N;
    p(unsafe { (*q).inc() });
    p(make(7).num());
    p(make(8).inc());
    p(N(9).take());
    p({ N(10) }.num());
    p(if n.num() > 5 { N(1) } else { N(2) }.num());
    p((&&&n).num());
    p((*&n).take());
    let mut a = [N(1), N(2), N(3)];
    for i in 0..3 {
        a[i].inc();
    }
    p(a[0].num() * 100 + a[1].num() * 10 + a[2].num());
    nl();
}
