// SPEC 11.3. Inherent methods win over trait methods at the same step of the lookup, but not at an earlier one.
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

trait Tr {
    fn both_ref(&self) -> i64;
    fn by_value(self) -> i64;
    fn shared(&self) -> i64;
    fn assoc() -> i64;
}
#[derive(Clone, Copy)]
struct S(i64);
impl S {
    fn both_ref(&self) -> i64 {
        self.0
    }
    // The trait's takes `self`, which is tried before `&self`.
    fn by_value(&self) -> i64 {
        self.0 + 1
    }
    // The trait's takes `&self`, which is tried before `&mut self`.
    fn shared(&mut self) -> i64 {
        self.0 + 2
    }
    fn assoc() -> i64 {
        3
    }
}
impl Tr for S {
    fn both_ref(&self) -> i64 {
        100
    }
    fn by_value(self) -> i64 {
        101
    }
    fn shared(&self) -> i64 {
        102
    }
    fn assoc() -> i64 {
        103
    }
}
// Inside a generic fn only the bound counts.
fn generic<T: Tr>(t: T) -> i64 {
    t.both_ref() * 1000 + t.shared() + T::assoc()
}
fn main() {
    let mut s = S(10);
    p(s.both_ref());
    p(s.by_value());
    p(s.shared());
    p(S::assoc());
    nl();
    p(S::both_ref(&s));
    p(S::by_value(&s));
    p(S::shared(&mut s));
    nl();
    p(<S as Tr>::both_ref(&s));
    p(Tr::by_value(s));
    p(<S as Tr>::shared(&s));
    p(<S as Tr>::assoc());
    nl();
    // On a reference: `&S` is tried first, and fits the inherent `&self`.
    let r = &s;
    p(r.both_ref());
    p(r.by_value());
    p(r.shared());
    let m = &mut s;
    // `&mut S` by value: the inherent `&mut self`.
    p(m.shared());
    p(m.both_ref());
    nl();
    p(generic(S(1)));
    nl();
}
