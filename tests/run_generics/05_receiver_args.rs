// Type arguments taken from the receiver: in order, swapped, repeated, nested, and not yet inferred.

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

struct Two<A, B> {
    a: A,
    b: B,
}
// Parameters in the type's own order, plus one of the method's own.
impl<A, B> Two<A, B> {
    fn swap(self) -> Two<B, A> {
        Two { a: self.b, b: self.a }
    }
    fn with<C>(self, c: C) -> Two<Two<A, B>, C> {
        Two { a: self, b: c }
    }
    fn sizes(&self) -> u64 {
        (core::mem::size_of::<A>() * 100 + core::mem::size_of::<B>()) as u64
    }
    fn make(a: A, b: B) -> Two<A, B> {
        Two { a, b }
    }
}
struct Flip<A, B> {
    a: A,
    b: B,
}
// Declared the other way round: the receiver's first argument is this impl's second parameter.
impl<X, Y> Flip<Y, X> {
    fn first(self) -> Y {
        self.a
    }
    fn code(&self) -> u64 {
        (core::mem::size_of::<X>() * 100 + core::mem::size_of::<Y>()) as u64
    }
    fn back(self) -> Two<X, Y> {
        Two { a: self.b, b: self.a }
    }
}
struct Same<A, B> {
    a: A,
    b: B,
}
// One parameter used twice.
impl<T> Same<T, T> {
    fn pick(self, second: bool) -> T {
        if second {
            self.b
        } else {
            self.a
        }
    }
}
struct Deep<T> {
    v: T,
}
// Arguments that are themselves built from the parameters.
impl<P, Q> Deep<Two<Q, P>> {
    fn inner(self) -> Q {
        self.v.a
    }
    fn code(&self) -> u64 {
        (core::mem::size_of::<P>() * 100 + core::mem::size_of::<Q>()) as u64
    }
}
// Self's parameters used from another generic body, in another order.
fn cross<M, N>(m: M, n: N) -> u64 {
    let f = Flip { a: n, b: m };
    let c = f.code();
    let t = f.back();
    let s = t.sizes();
    let w = t.swap().with(7u16);
    c * 100000 + s * 10 + w.b as u64
}

fn main() {
    let t = Two { a: 1u8, b: 2u64 };
    line(t.sizes());
    let s = t.swap();
    line(s.sizes());
    line(s.a + s.b as u64);
    let w = s.with(5u16);
    line(w.sizes());
    line(w.a.a + w.b as u64);

    let f = Flip { a: 9u8, b: 300u32 };
    line(f.code());
    let b = f.back();
    line(b.sizes());
    line(b.a as u64 + b.b as u64);
    line(Flip { a: 77u64, b: 1u8 }.first());

    line(Same { a: 10u32, b: 20u32 }.pick(true) as u64);
    let d = Deep { v: Two { a: 3u16, b: 4u64 } };
    line(d.code());
    line(d.inner() as u64);

    // The integer types are still open when the methods are resolved.
    let o = Two { a: 1, b: 2 };
    let p = o.swap();
    let q: u8 = p.a;
    let r: i64 = p.b;
    line(q as u64 * 10 + r as u64);
    let mut h = Two::make(1, 2).swap();
    h.b = 250u8;
    line(h.sizes() + h.b as u64);

    line(cross(1u8, 2u32));
    line(cross(1u64, [0u16; 3]));
    line(cross(&1u8, "ab"));
}
