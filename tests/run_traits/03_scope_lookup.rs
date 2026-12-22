// Which method a name means: inherent first, step by step, and only traits in scope.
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

mod a {
    pub trait Loud {
        fn get(&self) -> u64;
        fn only(&self) -> u64 {
            50
        }
    }
    pub trait Quiet {
        fn hush(&self) -> u64 {
            1
        }
        fn shared(&self) -> u64;
    }
    impl Loud for super::S {
        fn get(&self) -> u64 {
            111
        }
    }
    impl Quiet for super::S {
        fn shared(&self) -> u64 {
            222
        }
    }
    impl Loud for super::Two {
        fn get(&self) -> u64 {
            333
        }
    }
}
mod b {
    pub trait Other {
        fn shared(&self) -> u64;
        fn hush(&self) -> u64 {
            2
        }
    }
    impl Other for super::S {
        fn shared(&self) -> u64 {
            444
        }
    }
    pub mod user {
        use super::*;
        pub fn f(s: &crate::S) -> u64 {
            s.shared() + s.hush()
        }
    }
}
mod c {
    pub use super::a::*;
}
mod d {
    use super::c::*;
    pub fn f(s: &super::S) -> u64 {
        s.shared() + s.hush() + s.only()
    }
}
mod e {
    use super::a::Quiet as Q;
    pub fn f(s: &super::S) -> u64 {
        s.shared() + Q::hush(s)
    }
}
pub struct S;
pub struct Two;
impl S {
    fn get(&self) -> u64 {
        1
    }
}
use a::Loud as _;

// By value comes before by reference, even for an inherent method.
trait ByVal {
    fn m(self) -> u64;
    fn n(&self) -> u64;
    fn r(&mut self) -> u64;
}
#[derive(Clone, Copy)]
struct V(u64);
impl V {
    fn m(&self) -> u64 {
        self.0
    }
    fn n(&self) -> u64 {
        self.0 + 1
    }
    fn r(&self) -> u64 {
        self.0 + 2
    }
}
impl ByVal for V {
    fn m(self) -> u64 {
        1000 + self.0
    }
    fn n(&self) -> u64 {
        2000 + self.0
    }
    fn r(&mut self) -> u64 {
        3000 + self.0
    }
}
// A bound on a parameter beats a trait that is merely in scope.
trait Bound {
    fn pick(&self) -> u64;
}
trait Everyone {
    fn pick(&self) -> u64;
}
impl Bound for V {
    fn pick(&self) -> u64 {
        10
    }
}
impl<T> Everyone for T {
    fn pick(&self) -> u64 {
        20
    }
}
fn by_bound<T: Bound>(t: T) -> u64 {
    t.pick()
}
fn by_scope<T>(t: T) -> u64 {
    t.pick()
}

fn main() {
    line(S.get());
    line(S.only());
    line(Two.get());
    line(a::Loud::get(&S));
    line(b::user::f(&S));
    line(d::f(&S));
    line(e::f(&S));
    let mut v = V(5);
    line(v.m());
    line(v.n());
    line(v.r());
    line((&v).m());
    line((&mut v).r());
    line(V::m(&v));
    line(<V as ByVal>::m(v));
    line(by_bound(v));
    line(by_scope(v));
    line(by_scope(V(1)));
}
