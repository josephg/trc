// An expansion imports a macro with the name of one of the library, whose own `use` is seen in the block it makes.
mod p {
    pub trait Told {
        fn told(self) -> String;
    }
    impl<T: std::fmt::Debug> Told for &T {
        fn told(self) -> String {
            format!("<{self:?}>")
        }
    }
    macro_rules! eq {
        ($a:expr, $b:expr) => {{
            if $a != $b {
                use crate::p::Told;
                println!("{} {}", (&$a).told(), (&$b).told());
            }
        }};
    }
    pub(crate) use eq as assert_eq;
}

macro_rules! before {
    ($n:ident, $e:expr) => {
        mod $n {
            use crate::p::assert_eq;
            pub fn f() {
                assert_eq!($e, 2);
            }
        }
    };
}
macro_rules! behind {
    ($n:ident, $e:expr) => {
        mod $n {
            pub fn f() {
                assert_eq!($e, 4);
            }
            use crate::p::assert_eq;
        }
    };
}
macro_rules! inside {
    ($e:expr) => {
        pub fn g() {
            use crate::p::assert_eq;
            assert_eq!($e, 6);
        }
    };
}
before!(a, 1);
behind!(b, 3);
inside!(5);

fn main() {
    a::f();
    b::f();
    g();
    assert_eq!(1, 1);
}
