// SPEC 11.3. Traits, impls and types in different modules; paths to traits in impls, bounds and calls.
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

mod api {
    pub trait Area {
        fn area(&self) -> i64;
        fn twice(&self) -> i64 {
            helper(self.area())
        }
    }
    // Called from a provided method that is used elsewhere.
    fn helper(n: i64) -> i64 {
        n * 2
    }
    pub mod deep {
        pub trait Named: super::Area {
            const ID: i64;
            fn id(&self) -> i64 {
                Self::ID + self.area()
            }
        }
        pub(crate) trait Inner {
            fn inner(&self) -> i64 {
                13
            }
        }
    }
    pub use self::deep::Named as Titled;
}
mod shapes {
    pub struct Sq(pub i64);
    pub struct Dot;
    impl super::api::Area for Sq {
        fn area(&self) -> i64 {
            self.0 * self.0
        }
    }
    impl crate::api::Titled for Sq {
        const ID: i64 = 1000;
    }
}
// An impl in a module that has neither the trait nor the type.
mod glue {
    use super::{api, shapes::Dot};
    impl api::Area for Dot {
        fn area(&self) -> i64 {
            1
        }
    }
    impl api::deep::Named for Dot {
        const ID: i64 = 2000;
    }
    impl api::deep::Inner for Dot {}
    impl<T: api::Area> api::deep::Inner for (T,) {
        fn inner(&self) -> i64 {
            self.0.area() + 14
        }
    }
}
mod user {
    use crate::api::deep::{self, Named as N};
    pub fn total<T>(t: &T) -> i64
    where
        T: N,
    {
        t.area() + t.twice() + t.id() + <T as deep::Named>::ID
    }
    pub fn inner(t: &impl_free::Two) -> i64 {
        use_inner(&t.0) + use_inner(&t.1)
    }
    fn use_inner<T: deep::Inner>(t: &T) -> i64 {
        t.inner()
    }
    pub mod impl_free {
        pub type One = (crate::shapes::Sq,);
        pub struct Two(pub crate::shapes::Dot, pub One);
    }
}
use api::Area;
fn main() {
    let s = shapes::Sq(5);
    p(s.area());
    p(s.twice());
    p(api::Titled::id(&s));
    p(<shapes::Dot as api::deep::Named>::ID);
    p(user::total(&s));
    p(user::total(&shapes::Dot));
    p(user::inner(&user::impl_free::Two(shapes::Dot, (shapes::Sq(3),))));
    p(shapes::Dot.twice());
    nl();
}
