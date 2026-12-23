// What may stand in front of a naked fn and between its parentheses.
#[cfg(not(target_family = "wasm"))]
mod m {
    use std::arch::naked_asm;
    #[deprecated] #[doc = "x"] #[unsafe(naked)] #[allow(unused)]
    pub extern "C" fn a(#[allow(unused)] x: u32, _: std::option::Option<&'static u8>, y: &[u8; 4]) { naked_asm!("ret") }
    pub struct N;
    impl N {
        #[unsafe(naked)] pub extern "C" fn s(&self, a: u32) { naked_asm!("ret") }
        #[unsafe(naked)] pub extern "C" fn t(self: &N) { naked_asm!("ret") }
    }
    #[unsafe(naked)] pub extern "C" fn g<T: Fn(u32) -> u32>(x: &T) { naked_asm!("ret") }
}
#[cfg(not(target_family = "wasm"))]
fn run() { #[allow(deprecated)] m::a(1, None, &[1; 4]); m::N.s(1); m::N.t(); m::g(&|x| x); }
#[cfg(target_family = "wasm")]
fn run() {}
fn main() { run(); println!("ok"); }
