// SPEC 11.3. Only traits in scope take part in method lookup: defined, imported, glob-imported, or imported `as
// _`.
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

struct S(i64);
mod loud {
    pub trait Loud {
        fn get(&self) -> i64;
        fn only_loud(&self) -> i64 {
            self.get() + 1
        }
    }
    impl Loud for super::S {
        fn get(&self) -> i64 {
            self.0 * 100
        }
    }
}
mod quiet {
    pub trait Quiet {
        fn get(&self) -> i64;
    }
    impl Quiet for super::S {
        fn get(&self) -> i64 {
            self.0
        }
    }
    pub trait Hidden {
        fn hidden(&self) -> i64 {
            7
        }
    }
    impl Hidden for super::S {}
}
// Defined here: in scope for the whole module, also before the definition.
mod defines {
    use super::S;
    pub fn run(s: &S) -> i64 {
        s.own()
    }
    trait Own {
        fn own(&self) -> i64;
    }
    impl Own for S {
        fn own(&self) -> i64 {
            self.0 + 5
        }
    }
}
mod by_name {
    use super::loud::Loud;
    pub fn run(s: &super::S) -> i64 {
        s.get()
    }
}
mod by_glob {
    use super::quiet::*;
    pub fn run(s: &super::S) -> i64 {
        s.get() + s.hidden()
    }
}
// `as _` twice in one module: no name, so no clash.
mod by_underscore {
    use super::loud::Loud as _;
    use super::quiet::Hidden as _;
    pub fn run(s: &super::S) -> i64 {
        s.get() + s.only_loud() + s.hidden()
    }
    pub fn path(s: &super::S) -> i64 {
        super::S::only_loud(s)
    }
}
mod renamed {
    use super::quiet::Quiet as Other;
    pub fn run(s: &super::S) -> i64 {
        s.get() * 2 + Other::get(s) + <super::S as Other>::get(s)
    }
}
// A public `as _` is found through a glob.
mod prelude {
    pub use super::loud::Loud as _;
}
mod by_prelude {
    use super::prelude::*;
    pub fn run(s: &super::S) -> i64 {
        s.get()
    }
}
// A parent's imports do not count for a child, nor a child's for a parent.
mod parent {
    use super::loud::Loud as _;
    pub fn run(s: &super::S) -> i64 {
        s.get() + child::run(s)
    }
    mod child {
        use crate::quiet::Quiet as _;
        pub fn run(s: &crate::S) -> i64 {
            s.get()
        }
    }
}
// A bound supplies its methods whether or not the trait is in scope.
fn bound<T: loud::Loud>(t: &T) -> i64 {
    t.get() + t.only_loud()
}
fn main() {
    let s = S(3);
    p(defines::run(&s));
    p(by_name::run(&s));
    p(by_glob::run(&s));
    p(by_underscore::run(&s));
    p(by_underscore::path(&s));
    p(renamed::run(&s));
    p(by_prelude::run(&s));
    p(parent::run(&s));
    nl();
    // Nothing is in scope here, but paths work.
    p(loud::Loud::get(&s));
    p(quiet::Quiet::get(&s));
    p(<S as quiet::Hidden>::hidden(&s));
    p(bound(&s));
    nl();
}
