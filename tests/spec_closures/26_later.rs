// SPEC 11.4 with 11.2. Types that are open when a closure is made or passed, and are fixed by what follows.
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
enum Opt<T> {
    None,
    Some(T),
}
impl<T> Opt<T> {
    fn map<U, F: FnOnce(T) -> U>(self, f: F) -> Opt<U> {
        match self {
            Opt::Some(x) => Opt::Some(f(x)),
            Opt::None => Opt::None,
        }
    }
    fn and_then<U, F: FnOnce(T) -> Opt<U>>(self, f: F) -> Opt<U> {
        match self {
            Opt::Some(x) => f(x),
            Opt::None => Opt::None,
        }
    }
    fn or_else<F: FnOnce() -> Opt<T>>(self, f: F) -> Opt<T> {
        match self {
            Opt::Some(_) => self,
            Opt::None => f(),
        }
    }
    fn get_or<F: FnOnce() -> T>(self, f: F) -> T {
        match self {
            Opt::Some(x) => x,
            Opt::None => f(),
        }
    }
    fn filter<F: FnOnce(&T) -> bool>(self, f: F) -> Opt<T> {
        if let Opt::Some(x) = self {
            if f(&x) {
                return Opt::Some(x);
            }
        }
        Opt::None
    }
}
struct Bag<T> {
    v: [Opt<T>; 4],
    n: usize,
}
impl<T: Copy> Bag<T> {
    fn new() -> Bag<T> {
        Bag {
            v: [Opt::None; 4],
            n: 0,
        }
    }
    fn push(&mut self, t: T) {
        self.v[self.n] = Opt::Some(t);
        self.n += 1;
    }
    fn each<F: FnMut(T)>(&self, mut f: F) {
        for i in 0..self.n {
            if let Opt::Some(x) = self.v[i] {
                f(x);
            }
        }
    }
}
fn from<T, F: Fn(i64) -> T>(f: F) -> T {
    f(4)
}
fn main() {
    let k = 3;
    p(Opt::Some(4u8)
        .map(|x| x as i64 * k)
        .map(|y| (y, y > 5))
        .get_or(|| (0, false))
        .0);
    p(Opt::None.map(|x: i64| x * k).get_or(|| k + 7));
    p(Opt::Some(4)
        .and_then(|x| if x > 3 { Opt::Some(x * 2) } else { Opt::None })
        .get_or(|| 1i64));
    p(Opt::Some(3)
        .and_then(|x| if x > 3 { Opt::Some(x * 2) } else { Opt::None })
        .get_or(|| 1i64));
    p(Opt::Some(3i64)
        .filter(|x| *x > 3)
        .or_else(|| Opt::Some(30))
        .map(|x| x + 1)
        .get_or(|| 0));
    nl();
    // The element type is known only after closures have been made that use the bag.
    let mut b = Bag::new();
    let mut fill = |x| {
        b.push(x);
        b.push(x);
    };
    fill(200u8);
    b.push(1);
    let mut t = 0;
    b.each(|x| t += x as i64);
    p(t);
    // A result type fixed by annotation, by an operand and by a call.
    let a: u16 = from(|x| x as u16 + 1);
    p(a as i64);
    let c = from(|x| if x > 3 { 7 } else { 8 }) + 1u8;
    p(c as i64);
    let mut acc = Opt::None;
    let mut put_in = |x| acc = Opt::Some(x);
    put_in(5i16);
    p(acc.get_or(|| -1) as i64);
    // An open integer in a capture and in a result is i32 in the end.
    let n = 7;
    let f = || n;
    p(core::mem::size_of::<i32>() as i64 * f() as i64);
    let e = || [];
    let v: [u8; 0] = e();
    p(v.len() as i64);
    let z = |x| (x, 1);
    let r: (char, u64) = z('a');
    p(r.0 as i64 + r.1 as i64);
    nl();
}
