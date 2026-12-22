// Closures inside generic fns, impls and trait methods.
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
trait Num: Copy {
    const TWO: Self;
    fn plus(self, o: Self) -> Self;
    fn show(self);
    fn double(self) -> Self {
        let f = |x: Self| x.plus(self);
        f(self)
    }
    fn many(self) -> [Self; 2] {
        let f = move || [self, Self::TWO];
        f()
    }
}
impl Num for i64 {
    const TWO: i64 = 2;
    fn plus(self, o: i64) -> i64 {
        self + o
    }
    fn show(self) {
        p(self)
    }
}
#[derive(Clone, Copy)]
struct V2(i64, i64);
impl Num for V2 {
    const TWO: V2 = V2(2, 2);
    fn plus(self, o: V2) -> V2 {
        let f = |a: i64, b| a + b;
        V2(f(self.0, o.0), f(self.1, o.1))
    }
    fn show(self) {
        p(self.0);
        p(self.1)
    }
}
impl Num for () {
    const TWO: () = ();
    fn plus(self, _: ()) {}
    fn show(self) {
        p(0)
    }
}
impl Num for &str {
    const TWO: &'static str = "two";
    fn plus(self, o: Self) -> Self {
        if self.len() > o.len() { self } else { o }
    }
    fn show(self) {
        p(self.len() as i64)
    }
}
fn each<T: Num, F: FnMut(T) -> T>(xs: [T; 3], mut f: F) -> [T; 3] {
    let g = |x| f(x);
    map3(xs, g)
}
fn map3<T: Copy, U, F: FnMut(T) -> U>(x: [T; 3], mut f: F) -> [U; 3] {
    [f(x[0]), f(x[1]), f(x[2])]
}
fn work<T: Num>(a: T, b: T) {
    let mut last = a;
    let r = each([a, b, T::TWO], |x| {
        let y = x.plus(last);
        last = x;
        y
    });
    for i in 0..3 {
        r[i].show();
    }
    last.show();
    let k = move || a.plus(b);
    k().show();
    k().double().show();
    k().many()[1].show();
    let pairs = map3(r, |x| (x, core::mem::size_of::<T>()));
    pairs[0].0.show();
    p(pairs[2].1 as i64);
    nl();
}
struct Pipe<T, F>(T, F);
impl<T: Copy, F: Fn(T) -> T> Pipe<T, F> {
    fn then<G: Fn(T) -> T>(self, g: G) -> T {
        let f = self.1;
        let h = |x| g(f(x));
        h(h(self.0))
    }
}
fn count<T: Num>(n: u32, t: T, f: fn(T) -> T) -> T {
    if n == 0 {
        t
    } else {
        count(n - 1, f(t), |x| x.double())
    }
}
fn main() {
    work(3i64, 4);
    work(V2(1, 2), V2(3, 4));
    work((), ());
    work("abc", "de");
    p(Pipe(3i64, |x| x + 1).then(|x| x * 2));
    p(Pipe(3u8, |x| x + 1).then(|x| x * 2) as i64);
    count(3, 5i64, |x| x + 1).show();
    count(2, V2(1, 2), |x| x).show();
    nl();
}
