// `<-` and `...` are one token for the macros of another crate, too, also of one that a macro there makes, and where
// such a macro writes them itself.
//@ a.rs:
#[macro_use]
mod inner;
make!(made, $);
//@ inner.rs
#[macro_export]
macro_rules! signs {
    ($x:literal, ...) => { "dots" };
    ($x:ident <- $y:ident) => { "arrow" };
    ($a:tt) => { "one" };
    ($($t:tt)*) => { "more" };
}
#[macro_export]
macro_rules! writes { ($x:ident) => { ($crate::signs!($x <- $x), $crate::signs!("a", ...), $crate::signs!($x < - $x), $crate::signs!(<-)) }; }
#[macro_export]
macro_rules! make {
    ($name:ident, $d:tt) => {
        #[macro_export]
        macro_rules! $name { ($d x:ident <- $d y:tt) => { ["made", $crate::signs!($d x <- $d x), $crate::signs!($d y)] }; ($d ($d t:tt)*) => { ["not"; 3] }; }
    };
}
//@ main.rs: a
a::make!(own, $);
fn main() {
    println!("{} {} {} {}", a::signs!("a", ...), a::signs!(x <- y), a::signs!(x < - y), a::signs!(...));
    println!("{:?} {:?} {:?}", a::writes!(x), a::made!(x <- ...), own!(x <- <-));
    println!("{:?} {:?}", a::made!(x < - y), own!(x <- .. .));
}
//@ expected
dots arrow more one
("arrow", "dots", "more", "one") ["made", "arrow", "one"] ["made", "arrow", "one"]
["not", "not", "not"] ["not", "not", "not"]
