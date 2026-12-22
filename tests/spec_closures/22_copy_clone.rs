// SPEC 11.4. Closures are Copy or Clone if their captures are; each copy has its own state.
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

struct Nc(i64);
#[derive(Clone)]
struct Cl {
    n: i64,
}
#[derive(Clone, Copy)]
struct Hold<F> {
    f: F,
    k: i64,
}
trait Twin {
    fn twin(self) -> (Self, Self)
    where
        Self: Sized;
}
impl<F: Copy> Twin for F {
    fn twin(self) -> (F, F) {
        (self, self)
    }
}
fn two<F: Fn() -> i64 + Copy>(f: F) -> i64 {
    let g = f;
    let h = f;
    g() * 100 + h() * 10 + f()
}
fn dup<F: FnMut() -> i64 + Clone>(f: &F) -> i64 {
    let mut a = f.clone();
    let mut b = f.clone();
    a();
    a() * 10 + b()
}
fn eat(c: Cl) -> i64 {
    c.n
}
fn spend<F: FnOnce() -> i64 + Clone>(f: F) -> i64 {
    f.clone()() + f() * 100
}
fn main() {
    // A shared reference is Copy, whatever is behind it.
    let c = Nc(4);
    let f = || c.0;
    p(two(f));
    p(two(f) + f());
    // Copies of a mutating closure go separate ways.
    let mut n = 0;
    let mut a = move || {
        n += 1;
        n
    };
    a();
    let mut b = a;
    a();
    a();
    p(a());
    p(b());
    p(n);
    p(dup(&b));
    p(b());
    let mut c = b.clone();
    c();
    p(c() * 10 + b());
    nl();
    // Clone, but not Copy.
    let v = Cl { n: 7 };
    let f = move || v.n;
    let g = f.clone();
    p(f() + g());
    let v = Cl { n: 8 };
    p(spend(move || eat(v)));
    // In a derived struct, and through a blanket impl.
    let base = 5;
    let h = Hold {
        f: |x: i64| x + base,
        k: 1,
    };
    let mut i = h;
    i.k = 2;
    let j = i.clone();
    p((h.f)(h.k) * 100 + (i.f)(i.k) * 10 + (j.f)(j.k));
    let t = (|| base * 2).twin();
    p((t.0)() + (t.1)());
    // Fn items and pointers.
    let g: fn(i64) = p;
    let h = g;
    g(1);
    h.clone()(2);
    let i = nl;
    let j = i;
    i();
    j.clone()();
}
