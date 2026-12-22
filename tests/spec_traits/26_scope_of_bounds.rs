// SPEC 11.3: a parameter gets the methods of its bounds, and of their supertraits, without the traits in scope; other
// types need the trait in scope, even if a where-clause proves the bound.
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

mod m {
    pub trait Base {
        fn base(&self) -> i64;
    }
    pub trait Num: Base {
        fn num(&self) -> i64;
    }
    pub trait Tr {
        type Out: Num;
        fn out(&self) -> Self::Out;
    }
    impl Base for u8 {
        fn base(&self) -> i64 {
            *self as i64 + 100
        }
    }
    impl Num for u8 {
        fn num(&self) -> i64 {
            *self as i64
        }
    }
    impl Tr for u8 {
        type Out = u8;
        fn out(&self) -> u8 {
            *self + 1
        }
    }
}
trait Local: m::Num {
    fn local(&self) -> i64 {
        self.num() * 2 + self.base()
    }
}
impl Local for u8 {}
// Nothing of `m` is in scope here.
fn param<T: m::Num>(t: &T) -> i64 {
    t.num() + t.base()
}
fn through_local<T: Local>(t: &T) -> i64 {
    t.num() + t.base() + t.local()
}
fn by_path<T: m::Tr>(t: &T) -> i64 {
    <T::Out as m::Num>::num(&t.out()) + m::Base::base(&t.out())
}
mod inner {
    use super::m::{Num as _, Tr};
    // `Num` by an import without a name.
    pub fn projection<T: Tr>(t: &T) -> i64 {
        t.out().num()
    }
}
fn main() {
    p(param(&1u8));
    p(through_local(&2u8));
    p(by_path(&3u8));
    p(inner::projection(&4u8));
    nl();
}
