// SPEC 11.3. Many instances of one body: aggregates of several sizes through `T`, results in place, by value and
// by reference.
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

struct Big {
    a: [u64; 5],
    b: u8,
}
enum E {
    A(u32),
    B { x: u64, y: u16 },
}
trait Val {
    fn new(n: u64) -> Self;
    fn sum(&self) -> u64;
    fn bump(&mut self);
    fn eat(self) -> u64;
}
impl Val for u8 {
    fn new(n: u64) -> u8 {
        n as u8
    }
    fn sum(&self) -> u64 {
        *self as u64
    }
    fn bump(&mut self) {
        *self = self.wrapping_add(1);
    }
    fn eat(self) -> u64 {
        self as u64
    }
}
impl Val for () {
    fn new(_n: u64) {}
    fn sum(&self) -> u64 {
        3
    }
    fn bump(&mut self) {}
    fn eat(self) -> u64 {
        4
    }
}
impl Val for Big {
    fn new(n: u64) -> Big {
        Big { a: [n, 1, 2, 3, n], b: n as u8 }
    }
    fn sum(&self) -> u64 {
        self.a[0] + self.a[4] * 10 + self.b as u64
    }
    fn bump(&mut self) {
        self.a[4] += 1;
        self.b.bump();
    }
    fn eat(self) -> u64 {
        self.sum() + self.a[2]
    }
}
impl Val for E {
    fn new(n: u64) -> E {
        if n % 2 == 0 { E::A(n as u32) } else { E::B { x: n, y: 9 } }
    }
    fn sum(&self) -> u64 {
        match self {
            E::A(n) => *n as u64,
            E::B { x, y } => *x * 10 + *y as u64,
        }
    }
    fn bump(&mut self) {
        match self {
            E::A(n) => *n += 1,
            E::B { y, .. } => *y += 1,
        }
    }
    fn eat(self) -> u64 {
        match self {
            E::A(n) => n as u64,
            E::B { x, .. } => x,
        }
    }
}
impl<A: Val, B: Val> Val for (A, B) {
    fn new(n: u64) -> (A, B) {
        (A::new(n), B::new(n + 1))
    }
    fn sum(&self) -> u64 {
        self.0.sum() * 1000 + self.1.sum()
    }
    fn bump(&mut self) {
        self.0.bump();
        self.1.bump();
    }
    fn eat(self) -> u64 {
        let (a, b) = self;
        a.eat() + b.eat()
    }
}
impl<T: Val> Val for [T; 2] {
    fn new(n: u64) -> [T; 2] {
        [T::new(n), T::new(n + 2)]
    }
    fn sum(&self) -> u64 {
        self[0].sum() + self[1].sum()
    }
    fn bump(&mut self) {
        for i in 0..2 {
            self[i].bump();
        }
    }
    fn eat(self) -> u64 {
        self.sum() + 1
    }
}
struct Pair<A, B> {
    small: u8,
    a: A,
    b: B,
}
fn pass<T: Val>(x: u64, t: T, y: u64) -> (u64, T, u64) {
    (y, t, x)
}
fn run<T: Val>(n: u64) {
    let mut t = T::new(n);
    p(t.sum() as i64);
    t.bump();
    let (a, mut t, b) = pass(1, t, 2);
    t.bump();
    let mut q = Pair { small: 200, a: t, b: T::new(n + a) };
    q.b.bump();
    let s = q.a.sum() + q.b.sum() + q.small as u64 + b;
    p(s as i64);
    q.a = q.b;
    p(q.a.eat() as i64);
    nl();
}
fn main() {
    run::<u8>(254);
    run::<()>(1);
    run::<Big>(6);
    run::<E>(4);
    run::<E>(5);
    run::<(u8, Big)>(7);
    run::<((), (E, u8))>(8);
    run::<[Big; 2]>(2);
    run::<([u8; 2], [(E, ()); 2])>(3);
}
