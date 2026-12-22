// Parts of variables are captured on their own.
extern "C" {
    fn putchar(c: i32) -> i32;
}
fn put(c: u8) {
    unsafe {
        putchar(c as i32);
    }
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    put(b'0' + (n % 10) as u8);
}
fn p(n: i64) {
    if n < 0 {
        put(b'-');
        num((n as u64).wrapping_neg());
    } else {
        num(n as u64);
    }
    put(b' ');
}
fn nl() {
    put(b'\n');
}
#[derive(Clone, Copy)]
struct In {
    a: i64,
    b: [i64; 3],
}
struct Out<'a> {
    i: In,
    j: In,
    r: &'a mut i64,
    s: &'a In,
    t: (i64, Tok),
}
struct Tok(i64);
fn take(t: Tok) -> i64 {
    t.0
}
fn run<F: FnOnce() -> i64>(f: F) -> i64 {
    f()
}
struct Counter {
    hits: i64,
    log: [i64; 4],
}
impl Counter {
    fn each<F: FnMut(i64)>(&self, mut f: F) {
        for i in 0..self.log.len() {
            f(self.log[i]);
        }
    }
    fn total(&mut self) -> i64 {
        let hits = &mut self.hits;
        let log = &self.log;
        let mut f = |i: usize| {
            *hits += 1;
            log[i]
        };
        f(0) + f(1)
    }
    fn bump(&mut self) -> i64 {
        let mut f = |d| {
            self.hits += d;
            self.log[0] += self.hits;
        };
        f(1);
        f(2);
        self.hits * 100 + self.log[0]
    }
}
fn main() {
    let mut z = 1;
    let y = In { a: 9, b: [8, 7, 6] };
    let mut o = Out { i: In { a: 1, b: [2, 3, 4] }, j: In { a: 5, b: [6, 7, 8] }, r: &mut z, s: &y, t: (3, Tok(4)) };
    {
        let mut w = || {
            o.i.a += 1;
            *o.r += o.s.b[1];
        };
        o.j.a = 50;
        w();
        w();
    }
    p(o.i.a);
    p(*o.r);
    // Copies of parts; the rest stays usable.
    let c = move || o.i.b[2] + o.i.a + o.s.a;
    o.i.a = 1000;
    p(c());
    p(o.i.a);
    p(run(|| take(o.t.1) + o.t.0));
    p(o.t.0);
    let t = (Tok(1), Tok(2), 5);
    let f = || {
        let a = t.0;
        a.0 + t.2
    };
    p(take(t.1));
    p(run(f));
    nl();
    let mut n = Counter { hits: 0, log: [1, 2, 3, 4] };
    p(n.total());
    p(n.bump());
    let mut s = 0;
    n.each(|x| s = s * 10 + x);
    p(s);
    let mut b = (1i64, (2i64, 3i64));
    let mut f = move || {
        b.1 .0 += 1;
        b.1 .0 + b.1 .1 + b.0
    };
    p(f() + f());
    p(b.1 .0);
    // Matching.
    let e = Some3::B(4, Tok(6));
    let g = || match &e {
        Some3::A => 0,
        Some3::B(x, t) => *x + t.0,
    };
    p(g());
    let g = || match e {
        Some3::A => 0,
        Some3::B(x, t) => x + take(t),
    };
    p(run(g));
    nl();
}
enum Some3 {
    A,
    B(i64, Tok),
}
