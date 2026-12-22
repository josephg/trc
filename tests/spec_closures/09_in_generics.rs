// SPEC 11.4. Closures inside generic functions: they capture and take values of parameter types.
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

trait Val: Copy {
    const ZERO: Self;
    fn plus(self, o: Self) -> Self;
    fn num(&self) -> i64;
}
impl Val for i64 {
    const ZERO: i64 = 0;
    fn plus(self, o: i64) -> i64 {
        self + o
    }
    fn num(&self) -> i64 {
        *self
    }
}
impl Val for u8 {
    const ZERO: u8 = 0;
    fn plus(self, o: u8) -> u8 {
        self.wrapping_add(o)
    }
    fn num(&self) -> i64 {
        *self as i64
    }
}
impl<A: Val, B: Val> Val for (A, B) {
    const ZERO: (A, B) = (A::ZERO, B::ZERO);
    fn plus(self, o: (A, B)) -> (A, B) {
        (self.0.plus(o.0), self.1.plus(o.1))
    }
    fn num(&self) -> i64 {
        self.0.num() * 1000 + self.1.num()
    }
}
fn each<T, F: FnMut(&T)>(v: &[T], mut f: F) {
    for i in 0..v.len() {
        f(&v[i]);
    }
}
fn sum<T: Val>(v: &[T]) -> T {
    let mut t = T::ZERO;
    each(v, |x| t = t.plus(*x));
    t
}
fn size<T>(_: &T) -> i64 {
    core::mem::size_of::<T>() as i64
}
// The size of the closure depends on T.
fn hold<T: Copy>(t: T) -> i64 {
    let f = move || t;
    let a = f();
    size(&f) + size(&a) * 100
}
fn apply<T, R, F: Fn(T) -> R>(t: T, f: F) -> R {
    f(t)
}
fn pair<T: Val, U: Val>(t: T, u: U) -> i64 {
    let both = |a: T, b| -> (T, U) { (a.plus(t), b) };
    let r = both(t, u);
    let s = apply(r, |r| (r.1, r.0));
    s.num() + apply(u, |u| u.num())
}
// The same closure is instantiated with other closures.
fn wrap<F: Fn(i64) -> i64>(f: F, n: i64) -> i64 {
    let g = |x: i64| f(x) + n;
    if n == 0 {
        return g(1);
    }
    apply(n, |m| g(m) * g(0))
}
struct Stack<T> {
    v: [T; 4],
    n: usize,
}
impl<T: Val> Stack<T> {
    fn push(&mut self, t: T) -> &mut Stack<T> {
        self.v[self.n] = t;
        self.n += 1;
        self
    }
    fn fold<A, F: Fn(A, &T) -> A>(&self, a: A, f: F) -> A {
        let mut a = a;
        for i in 0..self.n {
            a = f(a, &self.v[i]);
        }
        a
    }
    fn total(&self) -> T {
        self.fold(T::ZERO, |a, b| a.plus(*b))
    }
    fn count<F: Fn(&T) -> bool>(&self, f: F) -> i64 {
        self.fold(0, |a, b| if f(b) { a + 1 } else { a })
    }
}
fn main() {
    p(sum(&[1i64, 2, 3]));
    p(sum(&[200u8, 100]) as i64);
    p(sum(&[(1i64, 2u8), (3, 4)]).num());
    nl();
    p(hold(1u8));
    p(hold(1i64));
    p(hold([1i64; 5]));
    p(hold(()));
    nl();
    p(pair(1i64, 2u8));
    p(pair(3u8, (4i64, 5u8)));
    let k = 2;
    p(wrap(|x| x * k, 5));
    p(wrap(|x| x - k, 0));
    p(wrap(|x| wrap(|y| y * x, 3), 4));
    nl();
    let mut s = Stack { v: [0i64; 4], n: 0 };
    s.push(5).push(6).push(7);
    p(s.total());
    p(s.count(|x| *x > 5));
    p(s.fold((0, 1), |a, b| (a.0 + *b, a.1 * *b)).1);
    nl();
}
