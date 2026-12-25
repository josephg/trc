//@ a.rs
#[macro_export] macro_rules! made { () => { pub fn seven() -> u8 { 7 } } }
//@ main.rs: a
// `#![cfg(..)]` in the body cuts out the fn with all that is in it: no macro is looked for there, and no lint speaks of it.
#![deny(warnings)]
#[cfg(all(debug_assertions, not(debug_assertions)))] macro_rules! gone { () => {} }
#[cfg(all(debug_assertions, not(debug_assertions)))] mod gone { macro_rules! gone_too { () => {} } }
// As in tokio: what a macro is given may begin with `#![..]` too, and it makes of it what it likes.
macro_rules! feature { (#![$m:meta] $($i:item)*) => { $(#[cfg($m)] $i)* } }
macro_rules! never { (#![cfg(any())] $($t:tt)*) => { $($t)* } }
macro_rules! deep { ({ #![cfg(any())] $($t:tt)* }) => { $($t)* } }
struct T;
impl T {
    feature! {
        #![all(unix, not(unix))]
        fn number(&self) -> u8 { missing!() }
    }
    feature! {
        #![any(unix, not(unix))]
        fn number(&self) -> u8 { 8 }
    }
}
fn used() -> u8 { 1 }
fn used_deep() -> u8 { 2 }
mod given {
    never! { #![cfg(any())] use super::used; a::made! {} pub fn one() -> u8 { used() } }
}
deep! { { #![cfg(any())] fn two() -> u8 { used_deep() } } }
fn main() {
    fn cut() {
        #![cfg(all(debug_assertions, not(debug_assertions)))]
        use missing::error as other;
        fn inner() -> missing::Result<u8> { missing::bail!("x") }
        fn second() -> other::Result<()> { other::made!(); let mut unused = 1; }
        macro_rules! idle { () => {} }
    }
    a::made!();
    println!("{} {} {} {} {}", seven(), T.number(), given::seven(), given::one(), two());
}
//@ expected
7 8 7 1 2
