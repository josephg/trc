pub mod proc {
    pub mod overloads {
        pub mod constructor_set {
            macro_rules! flags { ($(#[$m:meta])* $v:vis struct $n:ident: $t:ty { $($(#[$i:meta])* const $c:ident = $e:expr;)* }) => { #[derive(Clone, Copy, Debug)] $v struct $n($t); impl $n { $(pub const $c: Self = Self($e);)* pub const fn empty() -> Self { Self(0) } pub const fn union(self, o: Self) -> Self { Self(self.0 | o.0) } } } }
            flags! { pub(crate) struct ConstructorSet: u16 { const SCALAR = 1; const VECN = 2; } }
            macro_rules! constructor_set { ( $( $constr:ident )|* ) => { { use $crate::proc::overloads::constructor_set::ConstructorSet; ConstructorSet::empty() $( .union(ConstructorSet::$constr) )* } } }
            pub(in crate::proc::overloads) use constructor_set;
        }
        pub mod regular {
            use crate::proc::overloads::constructor_set::ConstructorSet;
            #[derive(Debug)]
            pub struct Regular {
                pub arity: usize,
                pub(crate) constructors: ConstructorSet,
            }
            macro_rules! regular { ( $arity:literal , $( $constr:ident )|* of $( $scalar:ident )|*) => { {
            use $crate::proc::overloads;
            use overloads::constructor_set::constructor_set;
            use overloads::regular::{Regular};
            Regular { arity: $arity, constructors: constructor_set!( $( $constr )|* ) }
        } }; }
            pub(in crate::proc::overloads) use regular;
        }
        pub mod math {
            use crate::proc::overloads::regular::regular;
            pub enum M {
                Abs,
                Sign,
            }
            impl M {
                pub fn f(self) -> impl std::fmt::Debug {
                    use self::M as Mf;
                    let s: Option<super::regular::Regular> = match self {
                        Mf::Abs => regular!(1, SCALAR|VECN of NUMERIC).into(),
                        Mf::Sign => regular!(2, VECN of X).into(),
                    };
                    s
                }
            }
        }
    }
}
fn main() {
    use proc::overloads::math::M;
    println!("{:?} {:?}", M::Abs.f(), M::Sign.f());
}
