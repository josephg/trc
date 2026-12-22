// SPEC 11.4. Closures as fields of generic structs, enums, tuples and arrays; calls of fields.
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

struct Map<S, F> {
    src: S,
    f: F,
}
trait Source {
    type Item;
    fn next(&mut self) -> Opt<Self::Item>;
}
enum Opt<T> {
    None,
    Some(T),
}
struct Up {
    n: i64,
    to: i64,
}
impl Source for Up {
    type Item = i64;
    fn next(&mut self) -> Opt<i64> {
        if self.n >= self.to {
            return Opt::None;
        }
        self.n += 1;
        Opt::Some(self.n)
    }
}
impl<S: Source, U, F: FnMut(S::Item) -> U> Source for Map<S, F> {
    type Item = U;
    fn next(&mut self) -> Opt<U> {
        match self.src.next() {
            Opt::Some(x) => Opt::Some((self.f)(x)),
            Opt::None => Opt::None,
        }
    }
}
struct Keep<S, F> {
    src: S,
    f: F,
}
impl<S: Source, F: Fn(&S::Item) -> bool> Source for Keep<S, F> {
    type Item = S::Item;
    fn next(&mut self) -> Opt<S::Item> {
        loop {
            match self.src.next() {
                Opt::Some(x) => {
                    if (self.f)(&x) {
                        return Opt::Some(x);
                    }
                }
                Opt::None => return Opt::None,
            }
        }
    }
}
fn sum<S: Source, F: Fn(S::Item) -> i64>(s: S, f: F) -> i64 {
    let mut s = s;
    let mut t = 0;
    loop {
        match s.next() {
            Opt::Some(x) => t += f(x),
            Opt::None => break,
        }
    }
    t
}
struct Pair<F, G>(F, G);
impl<F: Fn(i64) -> i64, G: Fn(i64) -> i64> Pair<F, G> {
    fn run(&self, x: i64) -> i64 {
        (self.1)((self.0)(x))
    }
    fn swap(self) -> Pair<G, F> {
        Pair(self.1, self.0)
    }
}
struct Hook<F> {
    name: u8,
    f: F,
}
impl<F> Hook<F> {
    // No bound on the type: only this method needs one.
    fn new(name: u8, f: F) -> Self {
        Hook { name, f }
    }
    fn fire<R>(&mut self, x: i64) -> R
    where
        F: FnMut(i64, u8) -> R,
    {
        (self.f)(x, self.name)
    }
    // A method with the name of the field.
    fn f(&self) -> i64 {
        -1
    }
}
fn main() {
    let k = 10;
    let m = Map {
        src: Up { n: 0, to: 5 },
        f: |x| x * k,
    };
    p(sum(m, |x| x));
    let mut seen = 0;
    let m = Map {
        src: Keep {
            src: Up { n: 0, to: 9 },
            f: |x: &i64| *x % 3 == 0,
        },
        f: |x| {
            seen += 1;
            (x, seen)
        },
    };
    p(sum(m, |t| t.0 * t.1));
    p(seen);
    nl();
    let q = Pair(|x| x + 1, |x| x * k);
    p(q.run(2));
    p((q.0)(5));
    p(q.swap().run(2));
    let mut log = 0;
    let mut h = Hook::new(b'a', |x: i64, n: u8| {
        log = log * 10 + x;
        n as i64 + x
    });
    p(h.fire(1));
    p(h.fire(2));
    p((h.f)(3, 0));
    p(h.f());
    p(log);
    nl();
    // Copies of one closure in an array, different closures in a tuple.
    let f = move |x: i64| x + k;
    let a = [f; 3];
    p(a[0](1) + a[2](2));
    let t = (f, |x: i64| x - k, 5i64);
    p((t.0)(t.2) * (t.1)(t.2));
    let o = Opt::Some(f);
    if let Opt::Some(g) = o {
        p(g(9));
    }
    let n = [[f, a[1]], [a[2], a[0]]];
    p(n[1][0](0));
    nl();
}
