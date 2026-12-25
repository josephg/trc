//! The lints that read the items together, with items, fields and arms cut out between them.
pub trait Load { async fn load(&self); }
#[cfg(any())]
pub fn cut(a: u32) -> u32 { a }
#[cfg(any())] macro_rules! none { () => {} }
#[test]
fn only_with_test() { unused() }
#[deprecated = "use `new`"]
pub fn old() {}
#[cfg(any())] pub struct Cut { a: u32 }
struct Part { read: u32, #[cfg(any())] cut: u32, lost: u32 }
fn unused() {}
pub fn assigned(p: u32) -> u32 {
    let mut x = p;
    #[cfg(any())] { unused(); }
    x = 2;
    let part = Part { read: x, #[cfg(any())] cut: 1, lost: 3 };
    match part.read { #[cfg(any())] 0 => 1, 1 => 2, _ => 3 }
}
#[cfg(any())] unsafe fn also_cut() { unused() }
pub fn calls(mut a: u32) -> u32 {
    old();
    let mut closure = move || { a += 1; a };
    closure()
}
pub fn endless() { endless() }
