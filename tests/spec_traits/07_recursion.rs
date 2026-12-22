// SPEC 11.3. Recursion through traits: on the value, on the type, and between two traits.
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

trait Depth {
    const D: i64;
    fn depth(&self) -> i64;
}
struct End;
struct Cons<A, B>(A, B);
impl Depth for End {
    const D: i64 = 0;
    fn depth(&self) -> i64 {
        0
    }
}
impl<A: Depth, B: Depth> Depth for Cons<A, B> {
    const D: i64 = A::D + B::D + 1;
    fn depth(&self) -> i64 {
        let (a, b) = (self.0.depth(), self.1.depth());
        if a > b { a + 1 } else { b + 1 }
    }
}
// The same instance calls itself.
trait Fib {
    fn fib(&self, n: i64) -> i64 {
        if n < 2 { self.base(n) } else { self.fib(n - 1) + Self::fib(self, n - 2) }
    }
    fn base(&self, n: i64) -> i64;
}
impl Fib for End {
    fn base(&self, n: i64) -> i64 {
        n
    }
}
// Two traits, each through a bound.
trait Even {
    fn even(&self, n: i64) -> bool;
}
trait Odd {
    fn odd(&self, n: i64) -> bool;
}
struct N;
impl Even for N {
    fn even(&self, n: i64) -> bool {
        n == 0 || ask_odd(self, n - 1)
    }
}
impl Odd for N {
    fn odd(&self, n: i64) -> bool {
        n != 0 && ask_even(self, n - 1)
    }
}
fn ask_even<T: Even>(t: &T, n: i64) -> bool {
    t.even(n)
}
fn ask_odd<T: Odd>(t: &T, n: i64) -> bool {
    t.odd(n)
}
// A list through raw pointers.
struct Node<T> {
    val: T,
    next: *const Node<T>,
}
trait Sum {
    fn sum(&self) -> i64;
}
impl Sum for i64 {
    fn sum(&self) -> i64 {
        *self
    }
}
impl<T: Sum> Sum for Node<T> {
    fn sum(&self) -> i64 {
        let rest = if self.next.is_null() { 0 } else { unsafe { (*self.next).sum() } };
        self.val.sum() + 10 * rest
    }
}
fn main() {
    let t = Cons(Cons(End, End), Cons(End, Cons(End, End)));
    p(t.depth());
    p(<Cons<Cons<End, End>, End> as Depth>::D);
    p(End.fib(15));
    p(N.even(10) as i64);
    p(N.even(11) as i64);
    p(ask_odd(&N, 7) as i64);
    nl();
    let c = Node { val: 3i64, next: 0 as *const Node<i64> };
    let b = Node { val: 2i64, next: &c };
    let a = Node { val: 1i64, next: &b };
    p(a.sum());
    let o = Node { val: a, next: 0 as *const Node<Node<i64>> };
    p(o.sum());
    nl();
}
