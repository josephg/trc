// SPEC 11.3. Names: parameters, fields, methods, types and traits that are called alike; `Self` against a
// parameter; keywords in place.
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

// The type namespace: a trait and a fn of one name.
trait Thing {
    fn thing(&self) -> i64;
}
#[allow(non_snake_case)]
fn Thing(n: i64) -> i64 {
    n + 1
}
struct T {
    len: i64,
    // A field and a method of one name.
    thing: i64,
}
impl Thing for T {
    fn thing(&self) -> i64 {
        self.thing * 2
    }
}
// The parameter hides the struct.
fn hides<T: Thing>(t: &T) -> i64 {
    t.thing()
}
// The trait's `len` beside the builtin one.
trait Len {
    fn len(&self) -> i64;
}
impl Len for T {
    fn len(&self) -> i64 {
        self.len
    }
}
impl Len for [u8; 2] {
    fn len(&self) -> i64 {
        22
    }
}
struct W;
trait WrappingAdd {
    fn wrapping_add(self, o: Self) -> Self;
}
impl WrappingAdd for W {
    fn wrapping_add(self, _o: W) -> W {
        W
    }
}
impl WrappingAdd for u8 {
    fn wrapping_add(self, _o: u8) -> u8 {
        77
    }
}
// Parameters of impl, trait and method that share names in no particular way.
trait Map<A> {
    fn map<B: Thing>(&self, a: A, b: &B) -> (A, i64);
}
impl<B> Map<B> for W {
    fn map<A: Thing>(&self, b: B, a: &A) -> (B, i64) {
        (b, a.thing())
    }
}
// An associated type called like another type.
trait Out {
    type W;
    fn w(&self) -> Self::W;
}
impl Out for W {
    type W = T;
    fn w(&self) -> T {
        T { len: 1, thing: 2 }
    }
}
fn main() {
    let t = T { len: 3, thing: 4 };
    p(Thing(1));
    p(t.thing);
    p(t.thing());
    p(hides(&t));
    p(t.len());
    p(t.len);
    nl();
    // Lookup on `[u8; 2]` finds the trait's before it gets to `[u8]`.
    p([1u8, 2].len());
    p([1u8, 2, 3].len() as i64);
    // The inherent one of `u8` wins.
    p(250u8.wrapping_add(10) as i64);
    p(WrappingAdd::wrapping_add(1u8, 2) as i64);
    W.wrapping_add(W);
    let (a, b) = W.map('q', &t);
    p(a as i64);
    p(b);
    p(W.w().thing);
    nl();
}
