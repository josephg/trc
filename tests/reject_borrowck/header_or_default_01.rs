// E0515
pub struct It<'a, T> { a: std::slice::IterMut<'a, T>, n: usize }
fn e<'a>() -> std::slice::IterMut<'a, u8> { [1, 2].iter_mut() } //~ ERROR
fn main() {}
