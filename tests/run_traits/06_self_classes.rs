// `Self` of every register class, through bounds, provided methods and many arguments.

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
trait Val: Sized {
    fn val(&self) -> u64;
    fn eat(self) -> u64 {
        self.val() + 1
    }
    fn id(self) -> Self {
        self
    }
    fn pick(self, other: Self, first: bool) -> Self {
        if first { self } else { other }
    }
    fn many(self, a: u8, b: Self, c: &str, d: u64, e: Self, f: &Self, g: (u8, u64), h: Self) -> u64 {
        self.val() + 2 * b.val() + a as u64 + c.len() as u64 + d + 3 * e.val() + 5 * f.val() + g.1 + 7 * h.val()
    }
    fn put(&mut self, v: Self) -> u64 {
        let old = self.val();
        *self = v;
        old
    }
}
struct Big(u64, u8, u64);
struct Empty;
#[derive(Clone, Copy)]
enum E {
    A,
    B,
}
enum F {
    A(u64),
    B(u8, u8),
}
impl Val for u8 {
    fn val(&self) -> u64 {
        *self as u64
    }
}
impl Val for i16 {
    fn val(&self) -> u64 {
        (*self as i64 + 40000) as u64
    }
}
impl Val for bool {
    fn val(&self) -> u64 {
        *self as u64 + 20
    }
}
impl Val for char {
    fn val(&self) -> u64 {
        *self as u64
    }
}
impl Val for &str {
    fn val(&self) -> u64 {
        self.len() as u64 * 11
    }
}
impl Val for &[u16] {
    fn val(&self) -> u64 {
        self.len() as u64 * 1000 + self[1] as u64
    }
}
impl Val for () {
    fn val(&self) -> u64 {
        77
    }
}
impl Val for Empty {
    fn val(&self) -> u64 {
        78
    }
}
impl Val for Big {
    fn val(&self) -> u64 {
        self.0 + self.1 as u64 + self.2
    }
}
impl Val for E {
    fn val(&self) -> u64 {
        match self {
            E::A => 5,
            E::B => 6,
        }
    }
}
impl Val for F {
    fn val(&self) -> u64 {
        match self {
            F::A(x) => *x,
            F::B(x, y) => (*x as u64) * 100 + *y as u64,
        }
    }
}
impl Val for (u8, u64) {
    fn val(&self) -> u64 {
        self.0 as u64 * 10 + self.1
    }
}
impl Val for [u8; 3] {
    fn val(&self) -> u64 {
        (self[0] + self[1] + self[2]) as u64
    }
}
impl Val for &u64 {
    fn val(&self) -> u64 {
        **self + 9
    }
}
impl Val for *const u8 {
    fn val(&self) -> u64 {
        self.is_null() as u64 + 60
    }
}

fn go<T: Val>(a: T, b: T, c: T, d: T, e: T) -> u64 {
    let mut t = a.id();
    let old = t.put(b);
    let f = t.pick(c, old % 2 == 0);
    let r = f.val();
    old + 10 * r + d.eat() + tail(e)
}
fn tail<T: Val>(t: T) -> u64 {
    let r = &t;
    r.val() + t.val() + t.eat()
}
fn many<T: Val>(a: T, b: T, c: T, d: T, f: &T) -> u64 {
    a.many(1, b, "four", 1000, c, f, (3, 5), d)
}

static X: [u64; 5] = [1, 2, 3, 4, 5];
static Y: [u16; 4] = [9, 8, 7, 6];

fn main() {
    line(go(1u8, 2, 3, 4, 5));
    line(go(-1i16, 2, -3, 4, -5));
    line(go(true, false, true, false, true));
    line(go('a', 'b', 'c', 'd', 'e'));
    line(go("a", "bc", "def", "", "ghij"));
    line(go(&Y[..], &Y[1..], &Y[2..], &Y[..2], &Y[1..3]));
    line(go((), (), (), (), ()));
    line(go(Empty, Empty, Empty, Empty, Empty));
    line(go(Big(1, 2, 3), Big(4, 5, 6), Big(7, 8, 9), Big(10, 11, 12), Big(1, 1, 1)));
    line(go(E::A, E::B, E::A, E::B, E::A));
    line(go(F::A(4), F::B(1, 2), F::A(9), F::B(3, 4), F::A(1)));
    line(go((1, 2), (3, 4), (5, 6), (7, 8), (9, 10)));
    line(go([1, 2, 3], [4, 5, 6], [7, 8, 9], [1, 1, 1], [2, 2, 2]));
    line(go(&X[0], &X[1], &X[2], &X[3], &X[4]));
    let n = 0 as *const u8;
    line(go(n, n, n, n, n));
    line(many(1u8, 2, 3, 4, &5));
    line(many("a", "bc", "def", "", &"ghij"));
    line(many((), (), (), (), &()));
    line(many(Big(1, 2, 3), Big(4, 5, 6), Big(7, 8, 9), Big(10, 11, 12), &Big(1, 1, 1)));
    line(many(E::A, E::B, E::A, E::B, &E::A));
    line("abc".val() + "abc".eat());
    line(().many(1, (), "x", 2, (), &(), (0, 0), ()));
}
