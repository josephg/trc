// Attributes on the parameters of a fn type and in lists of a declaration: some cut something out, the others say nothing.
type Call = unsafe extern "C" fn(#[cfg(any())] gone: String, #[cfg(all())] a: i32, #[allow(unused)] b: u8) -> i32;
type Plain<#[cfg(any())] X, #[allow(non_camel_case_types)] t> = fn(#[deny(unused)] t, #[cfg(any())] t) -> t;
struct Both<#[cfg(all())] 'a, #[cfg(any())] 'b, #[cfg(all())] T> {
    call: Call,
    plain: &'a Plain<T>,
}
unsafe extern "C" fn add(#[cfg(any())] c: u8, a: i32, #[allow(unused)] b: u8) -> i32 {
    a + b as i32
}
fn twice(x: u16) -> u16 {
    x * 2
}
fn main() {
    let plain: Plain<u16> = twice;
    let both = Both { call: add, plain: &plain };
    println!("{} {}", unsafe { (both.call)(40, 2) }, (both.plain)(21));
}
