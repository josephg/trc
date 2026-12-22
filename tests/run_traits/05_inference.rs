// Bounds that only a later statement decides, and integer variables as `Self`.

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
trait Make {
    fn make(n: u64) -> Self;
    fn code(&self) -> u64;
}
struct One(u8);
struct Big(u64, u64, u64);
struct W<T>(T);
impl Make for One {
    fn make(n: u64) -> Self {
        One(n as u8)
    }
    fn code(&self) -> u64 {
        self.0 as u64
    }
}
impl Make for Big {
    fn make(n: u64) -> Self {
        Big(n, n + 1, n + 2)
    }
    fn code(&self) -> u64 {
        self.0 * 100 + self.1 * 10 + self.2
    }
}
impl Make for u16 {
    fn make(n: u64) -> Self {
        n as u16
    }
    fn code(&self) -> u64 {
        *self as u64 + 5000
    }
}
impl<T: Make> Make for W<T> {
    fn make(n: u64) -> Self {
        W(T::make(n * 2))
    }
    fn code(&self) -> u64 {
        self.0.code() + 1
    }
}
trait Show {
    fn show(&self) -> u64;
    fn both<T: Show>(&self, t: T) -> u64 {
        self.show() * 100 + t.show()
    }
}
impl Show for i32 {
    fn show(&self) -> u64 {
        *self as u64 + 32
    }
}
impl Show for u8 {
    fn show(&self) -> u64 {
        *self as u64 + 8
    }
}
trait Only {
    fn only(self) -> u64;
}
impl Only for i64 {
    fn only(self) -> u64 {
        (self + 64) as u64
    }
}

fn new<T: Make>(n: u64) -> T {
    T::make(n)
}
fn show<T: Show>(t: T) -> u64 {
    t.show()
}
fn take_one(o: One) -> u64 {
    o.code()
}
fn take_u8(x: u8) -> u64 {
    x as u64
}
fn join<T: Make>(a: &T, b: &T) -> u64 {
    a.code() * 1000 + b.code()
}

fn main() {
    let a = new(3);
    let b = Make::make(4);
    let c = Make::make(1);
    line(take_one(a));
    let Big(x, y, z) = b;
    line(x + y + z);
    let d: W<Big> = c;
    line(d.code());
    let e = W(new(5));
    let f: W<u16> = e;
    line(f.code());
    let g = new(6);
    line(join(&g, &One(2)));
    let h = if x == 4 { new(9) } else { 7u16 };
    line(h.code());
    line(5.show());
    line(show(6));
    let n = 7;
    line(show(n));
    line(take_u8(n));
    line(3.both(4u8));
    line(2.only());
    line((-3).only());
    let mut v = new(1);
    let mut i = 0;
    while i < 3 {
        v = new(i);
        i += 1;
    }
    let w: u16 = v;
    line(w.code_of());
}
trait CodeOf {
    fn code_of(&self) -> u64;
}
impl CodeOf for u16 {
    fn code_of(&self) -> u64 {
        *self as u64
    }
}
