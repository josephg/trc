// Files that the module tree and macros name, before and behind a cut in a wrong place: what the first go has noted must not count.
macro_rules! file { ($(#[$a:meta])* $m:ident) => { $(#[$a])* pub mod $m; } }
#[path = "away/first.rs"]
pub mod a;
file! { made }
mod b {
    pub fn f() -> u32 { 1 }
}
const TEXT: &str = r##"
}
#[path = "away/none.rs"]
mod a;
mod none;
file! { none }
include!("none.rs");
macro_rules! file { () => {} }
mod x {
    #![no_std]
    #![no_implicit_prelude]
    #![recursion_limit = "1"]
    #[path = "none.rs"] mod y;
}
"##;
#[path = "away"]
mod c {
    #[path = "third.rs"]
    pub mod d;
    pub mod inner {
        pub mod e;
    }
    file! { #[path = "fourth.rs"] g }
}
include!("items.rs");
mod deep;
file! { #[path = "away/second.rs"] last }
macro_rules! count { () => { 0 }; ($a:tt $($t:tt)*) => { 1 + count!($($t)*) }; }
fn main() {
    let v: Vec<u32> = vec![a::f(), made::f(), b::f(), c::d::f(), c::inner::e::f(), c::g::f(), item(), deep::f(), last::f()];
    println!("{v:?} {} {}", TEXT.len(), count!(a b c d e));
}
