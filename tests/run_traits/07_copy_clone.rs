// `Copy` and `Clone`: as bounds, by structure, by `derive`, and `clone` as method, path and static call.

extern "C" {
    fn putchar(c: i32) -> i32;
}
fn num(n: u64) {
    if n >= 10 {
        num(n / 10);
    }
    unsafe {
        putchar(48 + (n % 10) as i32);
    }
}
fn line(n: u64) {
    num(n);
    unsafe {
        putchar(10);
    }
}

#[derive(Clone, Copy)]
struct P {
    a: u8,
    b: u64,
}
#[derive(Clone)]
struct C(u64, P);
#[derive(Clone, Copy)]
struct G<T> {
    t: T,
    n: u64,
}
#[derive(Clone, Copy)]
enum O<T> {
    None,
    Some(T),
}
struct Not(u64);

trait Num: Copy {
    fn num(self) -> u64;
    fn thrice(self) -> u64 {
        self.num() + self.num() + self.clone().num()
    }
}
impl Num for u16 {
    fn num(self) -> u64 {
        self as u64
    }
}
impl Num for P {
    fn num(self) -> u64 {
        self.a as u64 + self.b
    }
}
impl<T: Num> Num for G<T> {
    fn num(self) -> u64 {
        self.t.num() * self.n
    }
}
impl<T: Num> Num for O<T> {
    fn num(self) -> u64 {
        match self {
            O::None => 0,
            O::Some(t) => t.num() + 1,
        }
    }
}

fn copy<T: Copy>(t: &T) -> (T, T) {
    let a = *t;
    (a, *t)
}
fn fill<T: Copy>(t: T) -> [T; 3] {
    [t; 3]
}
fn clone<T: Clone>(t: &T) -> T {
    let r = t.clone();
    T::clone(&Clone::clone(&r))
}
fn sum<T: Num>(l: &[T]) -> u64 {
    let mut s = 0;
    let mut i = 0;
    while i < l.len() {
        s += l[i].num();
        i += 1;
    }
    s
}
fn refs<T>(t: &T) -> &T {
    t.clone()
}
fn is_copy<T: Copy>(_: T) -> u64 {
    1
}

static N: Not = Not(9);

fn main() {
    let p = P { a: 3, b: 4 };
    let (x, y) = copy(&p);
    line(x.num() * 10 + y.num());
    line(p.thrice());
    line(sum(&fill(p)));
    line(sum(&fill(5u16)));
    let mut c = C(7, p);
    let d = c.clone();
    c.0 = 100;
    line(d.0 + d.1.num() + c.0);
    let e = clone(&d);
    line(e.0);
    let g = G { t: O::Some(p), n: 3 };
    line(g.thrice());
    line(clone(&g).num() + g.num());
    line(O::<u16>::None.num());
    let r = refs(&N);
    line(r.0);
    let mut q = (&N).clone();
    line(q.0);
    q = &Not(1);
    line(q.0);
    let mut a = [1u8, 2, 3];
    let b = a.clone();
    a[0] = 50;
    line(b[0] as u64 + a[0] as u64);
    let s = "abc".clone();
    line(s.len() as u64);
    let t = (1u8, "xy", &N, [p, p]);
    line(is_copy(t) + is_copy(&N) + is_copy(()) + is_copy('c') + is_copy(&p as *const P) + is_copy(g));
    let u = copy(&t).1;
    line(u.0 as u64 + u.1.len() as u64 + (u.2).0 + (u.3)[1].num());
    let mut i = 5;
    let j = i.clone();
    i += 1;
    line(i as u64 * 10 + j as u64);
    let v = <(u8, C)>::clone(&(1, d));
    line(v.0 as u64 + (v.1).0);
}
