// Inherent impls of one generic type for different arguments may define the same names.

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

struct Pair<A, B> {
    a: A,
    b: B,
}
impl Pair<u8, u8> {
    const K: u64 = 1;
    fn sum(&self) -> u64 {
        self.a as u64 + self.b as u64
    }
    fn make() -> Self {
        Pair { a: 1, b: 2 }
    }
}
impl Pair<u16, bool> {
    const K: u64 = 2;
    fn sum(self) -> u64 {
        self.a as u64 * 1000 + self.b as u64
    }
    fn make() -> Self {
        Pair { a: 7, b: true }
    }
}
impl<T> Pair<(T, T), T> {
    fn sum(&mut self, t: T) -> u64 {
        self.b = t;
        77
    }
    fn first(self) -> T {
        self.a.0
    }
}
impl<T> Pair<&T, u32> {
    fn sum(&self, k: u64) -> u64 {
        self.b as u64 + k
    }
}
impl<A, B> Pair<A, B> {
    fn flip(self) -> Pair<B, A> {
        Pair { a: self.b, b: self.a }
    }
}

fn main() {
    line(Pair::<u8, u8>::make().sum());
    line(Pair::<u16, bool>::make().sum());
    let p: Pair<bool, u16> = Pair { a: false, b: 9 };
    line(p.flip().sum());
    let mut q = Pair { a: (3u8, 4u8), b: 5 };
    line(q.sum(6));
    line(q.b as u64);
    line(q.first() as u64);
    let x = 5i64;
    line(Pair { a: &x, b: 40 }.sum(2));
    line(Pair::<u8, u8>::K + 10 * Pair::<u16, bool>::K);
}
