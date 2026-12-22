// Closures and fn values in constants, provided methods, method values, and call forms.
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
trait Zero: Copy {
    const ID: fn(Self) -> Self = |x| x;
    fn zero() -> Self;
    fn size(&self) -> i64;
    fn again(&self) -> i64 {
        let f = || self.size() + 1;
        let g = |k: i64| f() * k;
        g(2)
    }
    fn some<F: Fn(&Self) -> i64>(&self, f: F) -> i64 {
        let g = |s: &Self| f(s) + s.size();
        g(self)
    }
}
impl Zero for i64 {
    fn zero() -> i64 {
        0
    }
    fn size(&self) -> i64 {
        8
    }
}
impl Zero for [i64; 3] {
    fn zero() -> Self {
        [1; 3]
    }
    fn size(&self) -> i64 {
        self[0] * 24
    }
}
trait Shape {
    fn area(&self) -> i64;
    fn with<R, F: FnOnce(i64) -> R>(&self, f: F) -> R {
        f(self.area())
    }
}
struct Sq(i64);
impl Shape for Sq {
    fn area(&self) -> i64 {
        self.0 * self.0
    }
}
fn make<T, F: Fn() -> T>(f: F) -> [T; 2] {
    [f(), f()]
}
fn zeros<T: Zero>() -> [T; 2] {
    make(T::zero)
}
fn a(x: i64) -> i64 {
    x + 1
}
fn b(x: i64) -> i64 {
    x * 2
}
static T: [fn(i64) -> i64; 4] = [a, |x| x * 3, b, |x| T0[(x & 1) as usize](x)];
static T0: [fn(i64) -> i64; 2] = [b, a];
const K: (fn(i64) -> i64, i64) = (|x| x - K2, 1);
const K2: i64 = 7;
const S: &[(&str, fn(i64) -> i64)] = &[("a", a), ("neg", |x| 0 - x)];
struct Tab<X> {
    f: fn(X) -> i64,
}
impl<X: Zero> Tab<X> {
    const Q: Tab<X> = Tab { f: |x| x.size() };
}
fn call1<F: Fn(i64) -> i64>(f: &&F) -> i64 {
    f(1) + (*f)(2) + (**f)(3)
}
fn call2<F: FnMut(i64) -> i64>(f: &mut F) -> i64 {
    let mut n = f(1);
    n += call3(&mut *f);
    n + call3(f)
}
fn call3<F: FnMut(i64) -> i64>(mut f: F) -> i64 {
    let g = &mut f;
    g(5)
}
fn opt(k: i64) -> Option1<fn(i64) -> i64> {
    if k == 0 { Option1::None1 } else { Option1::Some1(if k == 1 { a } else { b }) }
}
enum Option1<T> {
    None1,
    Some1(T),
}
fn rec(n: i64, f: &fn(i64) -> i64) -> i64 {
    if n == 0 { 0 } else { f(n) + rec(n - 1, f) }
}
fn grow<F: Fn(i64) -> i64 + Copy>(n: i64, f: F) -> i64 {
    if n == 0 { f(1) } else { grow(n - 1, f) + f(n) }
}
fn args(a: u8, b: i16, c: bool, d: char) -> i64 {
    a as i64 + b as i64 + c as i64 + d as i64
}
fn neg8(f: fn(i8) -> i8, x: i8) -> i64 {
    f(x) as i64
}
fn swap<T: Copy, F: Fn(T, T) -> (T, T)>(t: T, u: T, f: F) -> T {
    f(t, u).0
}
fn main() {
    p(5i64.again() + [2i64, 0, 0].again());
    p(4i64.some(|x| *x) + [3i64; 3].some(|x| x[2]));
    p((<i64 as Zero>::ID)(4));
    p(zeros::<[i64; 3]>()[1][2] + zeros::<i64>()[0]);
    p(Sq(5).with(|x| x + 1));
    p(Sq(5).with(|x| (x, 'c')).0);
    nl();
    for i in 0..4 {
        p(T[i](5));
    }
    p((K.0)(10) + K.1);
    for i in 0..S.len() {
        p((S[i].1)(5) + S[i].0.len() as i64);
    }
    p((Tab::<i64>::Q.f)(1) + (Tab::<[i64; 3]>::Q.f)([2, 0, 0]));
    nl();
    let k = 10;
    p(call1(&&|x| x + k));
    let mut n = 0;
    p(call2(&mut |x| {
        n += x;
        n
    }));
    p(n);
    for i in 0..3 {
        p(match opt(i) {
            Option1::Some1(f) => f(20),
            Option1::None1 => 0,
        });
    }
    p(rec(4, &(b as fn(i64) -> i64)));
    p(grow(5, |x| x * k));
    p(args(1, -2, true, 'a'));
    let ar: fn(u8, i16, bool, char) -> i64 = args;
    p(ar(255, -300, false, 'b'));
    p(neg8(|x| 0 - x, 127) + neg8(|x| x.wrapping_add(1), 127));
    p(swap(1u8, 2, |a, b| (b, a)) as i64);
    p(swap("abcd", "xy", |a, b| (b, a)).len() as i64);
    p(*swap(&k, &5, |a, b| (b, a)));
    nl();
    // The same closure, many times over; and a value that is held while it changes a variable.
    let mut s = 1i64;
    for i in 0..5 {
        let mut f = |d| {
            s = s * 2 + d;
            s
        };
        let x = f(i) + f(1) * f(0);
        p(x);
    }
    let mut z = 3;
    let y = z + {
        let mut f = || {
            z += 1;
            z
        };
        f() + f()
    } + z;
    p(y);
    nl();
    let div = |a: i64, b: i64| a / b;
    p(div(7, 2));
    p(div(7, k - 10));
}
