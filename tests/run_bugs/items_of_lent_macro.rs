// flags: --edition 2021
// A macro is given to another one, which calls it: the statics that it makes have one name, each in its own block.
#[macro_export]
macro_rules! each_code {
    ($mac:ident) => {
        $mac! {
            /// The first.
            ///
            /// More of it.
            First = 1,
            /// The second.
            Second = 2,
        }
    };
}
#[derive(Clone, Copy, Debug)]
enum Code { First, Second }
#[derive(Debug)]
enum Kind { Code(Code) }
fn kind(code: Code) -> &'static Kind {
    macro_rules! kinds {
        ( $( $(#[$attr:meta])* $name:ident = $discr:literal ),* $(,)? ) => {
            match code {
                $(
                    Code::$name => {
                        static KIND: Kind = Kind::Code(Code::$name);
                        &KIND
                    }
                )*
            }
        };
    }
    each_code!(kinds)
}
fn main() {
    println!("{:?} {:?}", kind(Code::First), kind(Code::Second));
}
