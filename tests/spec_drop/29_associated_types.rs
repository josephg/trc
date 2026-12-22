// SPEC 11.5 and 11.3. Values whose type is a projection, and trait methods that take and return owned values.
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

trait Source {
    type Item;
    const START: i64;
    fn next(&mut self) -> Opt<Self::Item>;
    fn skip(&mut self) -> bool {
        // Drops a value whose type only the impl knows.
        match self.next() {
            Opt::Some(_) => true,
            Opt::None => false,
        }
    }
    fn last(mut self) -> Opt<Self::Item>
    where
        Self: Sized,
    {
        let mut r = Opt::None;
        loop {
            match self.next() {
                Opt::None => return r,
                x => r = x,
            }
        }
    }
}
enum Opt<T> {
    None,
    Some(T),
}
struct Count {
    n: i64,
    g: D,
}
struct Plain {
    n: i64,
}
struct Zip<A, B> {
    a: A,
    b: B,
}
impl Source for Count {
    type Item = D;
    const START: i64 = 10;
    fn next(&mut self) -> Opt<D> {
        if self.n == 3 {
            return Opt::None;
        }
        self.n += 1;
        Opt::Some(D(Self::START + self.n))
    }
}
impl Source for Plain {
    type Item = i64;
    const START: i64 = 50;
    fn next(&mut self) -> Opt<i64> {
        self.n += 1;
        if self.n > 4 {
            Opt::None
        } else {
            Opt::Some(Self::START + self.n)
        }
    }
}
impl<A: Source, B: Source> Source for Zip<A, B> {
    type Item = (A::Item, B::Item);
    const START: i64 = A::START + B::START;
    fn next(&mut self) -> Opt<(A::Item, B::Item)> {
        let a = match self.a.next() {
            Opt::Some(a) => a,
            Opt::None => return Opt::None,
        };
        // If the second ends first, the first's item is dropped.
        match self.b.next() {
            Opt::Some(b) => Opt::Some((a, b)),
            Opt::None => Opt::None,
        }
    }
}
fn drain<S: Source>(mut s: S, keep: usize) -> usize {
    let mut n = 0;
    while let Opt::Some(x) = s.next() {
        n += 1;
        if n > keep {
            let _y = x;
            put(b'y');
        }
        put(b',');
    }
    n
}
fn hold<S: Source>(mut s: S) -> (Opt<S::Item>, S) {
    s.skip();
    let mut x = s.next();
    x = s.next();
    put(b'h');
    (x, s)
}
fn count(n: i64, g: i64) -> Count {
    Count { n, g: D(g) }
}
fn main() {
    p(drain(count(0, 90), 1) as i64);
    nl();
    p(drain(Plain { n: 0 }, 2) as i64);
    nl();
    p(drain(Zip { a: count(0, 91), b: Plain { n: 2 } }, 1) as i64);
    nl();
    p(drain(Zip { a: count(1, 92), b: count(2, 93) }, 0) as i64);
    nl();
    let (x, s) = hold(count(0, 94));
    if let Opt::Some(d) = &x {
        p(d.0);
    }
    p(s.g.0);
    nl();
    if let Opt::Some(d) = count(0, 95).last() {
        p(d.0);
    }
    if let Opt::Some((a, b)) = (Zip { a: Plain { n: 1 }, b: count(0, 96) }).last() {
        p(a + b.0);
    }
    nl();
}
