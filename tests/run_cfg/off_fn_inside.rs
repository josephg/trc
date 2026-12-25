// `#![cfg(..)]` in the body of a fn cuts out the whole fn, also what is in it. The examples of wasmtime do this.
fn cut() -> Missing {
    #![cfg(off)]
    use nowhere::nothing;
    fn inner() { missing!("a macro that is not there"); }
    missing!()
}
const unsafe fn cut() { #![cfg(off)] missing!() }
fn cut() -> u8 {
    #![cfg(not(off))]
    7
}
struct S;
impl S {
    fn method(&self) -> Missing { #![cfg(off)] missing!() }
    fn method(&self) -> u8 { #![cfg(all())] 9 }
    const unsafe fn both() -> Missing { #![cfg(off)] missing!() }
    const fn both() -> u8 { 3 }
}
fn main() {
    fn nested() {
        #![cfg_attr(all(), cfg(off))]
        mod m { pub struct S; }
        missing!();
    }
    fn nested() -> u8 {
        #![allow(dead_code)]
        fn unused() {}
        cut() + 1
    }
    println!("{} {} {} {}", cut(), nested(), S.method(), S::both());
}
