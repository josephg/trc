// SPEC 11.3. Candidate types and receiver steps between traits: `T`, `&T`, `&mut T`, then the same after a
// dereference.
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

trait Val {
    fn m(self) -> i64;
}
trait Ref {
    fn r(&self) -> i64;
}
trait Mut {
    fn w(&mut self) -> i64;
}
trait ByRef {
    fn m(&self) -> i64;
}
#[derive(Clone, Copy)]
struct A;
#[derive(Clone, Copy)]
struct B;
#[derive(Clone, Copy)]
struct C;
// A: both at step one and two. B: only on a reference. C: on both.
impl Val for A {
    fn m(self) -> i64 {
        1
    }
}
impl ByRef for A {
    fn m(&self) -> i64 {
        2
    }
}
impl ByRef for B {
    fn m(&self) -> i64 {
        3
    }
}
impl<'a> Val for &'a C {
    fn m(self) -> i64 {
        4
    }
}
impl Ref for C {
    fn r(&self) -> i64 {
        5
    }
}
impl<'a> Ref for &'a C {
    fn r(&self) -> i64 {
        6
    }
}
impl<'a> Ref for &'a mut C {
    fn r(&self) -> i64 {
        7
    }
}
impl Mut for C {
    fn w(&mut self) -> i64 {
        8
    }
}
impl<'a> Mut for &'a C {
    fn w(&mut self) -> i64 {
        9
    }
}
// Only on two references.
trait Deep {
    fn deep(&self) -> i64;
}
impl<'a> Deep for &'a B {
    fn deep(&self) -> i64 {
        10
    }
}
trait OnArray {
    fn first(&self) -> i64;
}
impl OnArray for [i64; 2] {
    fn first(&self) -> i64 {
        self[0]
    }
}
fn main() {
    let (a, b, mut c) = (A, B, C);
    p(a.m());
    p(b.m());
    // `C` by value has no `m`; `&C` by autoref fits `Val for &C`.
    p(c.m());
    let ra = &a;
    // `&A` by value: `ByRef::m` takes `&A`. The dereferenced `A` comes later.
    p(ra.m());
    let rra = &ra;
    // `&&A`: neither by value, nor by autoref; then `&A`.
    p(rra.m());
    nl();
    p(c.r());
    let rc = &c;
    // `&C` by value is the receiver of `Ref for C`.
    p(rc.r());
    p((&rc).r());
    p((&&rc).r());
    let mc = &mut c;
    // `&mut C` by value fits nothing; `&&mut C` by autoref is `Ref for &mut C`.
    p(mc.r());
    p(mc.w());
    p(c.w());
    nl();
    let mut rc = &c;
    // `&C` by value and `&&C` fit nothing, `&mut &C` does.
    p(rc.w());
    nl();
    p((&b).deep());
    let rb = &b;
    p(rb.deep());
    p(b.m() + (&&&b).m());
    p([30, 40].first());
    let arr = [50i64, 60];
    p((&&arr).first());
    nl();
}
