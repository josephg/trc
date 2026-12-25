// Thousands of `#[doc = concat!(..)]` from macros: each took room of its own, until there was none.
macro_rules! one { ($n:ident) => { #[doc = concat!("The word `", stringify!($n), "`.")] #[allow(dead_code)] pub const $n: u32 = 1; } }
macro_rules! many {
    ($($m:ident)*) => { $(mod $m { mod a { many!(@ A B C D E F G H); } mod b { many!(@ A B C D E F G H); } mod c { many!(@ A B C D E F G H); } mod d { many!(@ A B C D E F G H); } })* };
    (@ $($n:ident)*) => { $(mod $n { one!(A); one!(B); one!(C); one!(D); one!(E); one!(F); one!(G); one!(H); one!(I); one!(J); one!(K); one!(L); one!(M); one!(N); one!(O); one!(P); })* };
}
many!(a b c d e f g h i j);

fn main() { println!("ok"); }
