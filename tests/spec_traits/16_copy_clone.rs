// SPEC 11.3. `Copy` and `Clone`: derived, structural, as bounds, and what each lets generic code do.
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
struct P {
    a: i64,
    b: bool,
}
// `Clone` only.
#[derive(Clone)]
struct Q {
    p: P,
    n: i64,
}
// The impls need `T: Clone` and `T: Copy`.
#[derive(Clone, Copy)]
enum E<T> {
    None,
    One(T),
    Two { x: T, y: i64 },
}
struct NoClone(i64);
trait Num {
    fn num(&self) -> i64;
}
impl Num for P {
    fn num(&self) -> i64 {
        self.a * 2 + self.b as i64
    }
}
impl Num for Q {
    fn num(&self) -> i64 {
        self.p.num() * 100 + self.n
    }
}
impl Num for i64 {
    fn num(&self) -> i64 {
        *self
    }
}
impl<T: Num> Num for E<T> {
    fn num(&self) -> i64 {
        match self {
            E::None => 0,
            E::One(t) => t.num(),
            E::Two { x, y } => x.num() + *y,
        }
    }
}
fn twice<T: Copy + Num>(t: T) -> i64 {
    // Used after a move, and read through a reference.
    let u = t;
    let r = &t;
    let v = *r;
    let w = [t; 3];
    t.num() + u.num() + v.num() + w[2].num()
}
fn cloned<T: Clone + Num>(t: &T) -> i64 {
    let mut u = t.clone();
    let n = u.num();
    u = Clone::clone(t);
    n + <T as Clone>::clone(&u).num()
}
// `Copy` implies `Clone`.
fn copy_clones<T: Copy>(t: &T) -> T {
    t.clone()
}
fn two<A: Clone, B: Clone>(x: &(A, B)) -> (B, A) {
    let (a, b) = x.clone();
    (b, a)
}
trait Dup: Clone {
    fn dup(&self) -> (Self, Self) {
        (self.clone(), self.clone())
    }
}
impl Dup for Q {}
fn main() {
    let p1 = P { a: 4, b: true };
    let q = Q { p: p1, n: 5 };
    p(twice(p1));
    p(twice(7i64));
    p(twice(E::One(p1)));
    p(cloned(&q));
    p(cloned(&E::Two { x: q.clone(), y: 3 }));
    p(cloned(&E::<i64>::None));
    nl();
    let mut c = q.clone();
    c.n = 9;
    c.p.a = 1;
    p(q.num());
    p(c.num());
    p(copy_clones(&(1u8, 'x', &q)).0 as i64);
    let (n, q2) = two(&(q.clone(), 6i64));
    p(n + q2.num());
    let (d, e) = q.dup();
    p(d.num() - e.num());
    let a = [q.clone(), c];
    let b = a.clone();
    p(b[1].num());
    nl();
    // References, pointers and the like are `Copy` whatever they refer to.
    let nc = NoClone(12);
    let r = &nc;
    let s = copy_clones(&r);
    p(s.0 + r.0);
    let raw = r as *const NoClone;
    let raw2 = raw.clone();
    p(unsafe { (*raw).0 + (*raw2).0 });
    // On a reference to a type without `Clone`, the reference is cloned.
    let t: &NoClone = r.clone();
    p(t.0);
    nl();
}
