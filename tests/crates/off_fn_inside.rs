//@ a.rs
#[macro_export] macro_rules! made { () => { pub fn seven() -> u8 { 7 } } }
//@ main.rs: a
// `#![cfg(..)]` in the body cuts out the fn with all that is in it: no macro is looked for there, and no lint speaks of it.
#![deny(warnings)]
#[cfg(all(debug_assertions, not(debug_assertions)))] macro_rules! gone { () => {} }
#[cfg(all(debug_assertions, not(debug_assertions)))] mod gone { macro_rules! gone_too { () => {} } }
fn main() {
    fn cut() {
        #![cfg(all(debug_assertions, not(debug_assertions)))]
        use missing::error as other;
        fn inner() -> missing::Result<u8> { missing::bail!("x") }
        fn second() -> other::Result<()> { other::made!(); let mut unused = 1; }
        macro_rules! idle { () => {} }
    }
    a::made!();
    println!("{}", seven());
}
//@ expected
7
