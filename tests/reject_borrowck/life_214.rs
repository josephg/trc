// E0310
#![allow(warnings)]
pub struct N<T: 'static>(T); pub enum S<T> { A, B { x: u8, y: N<T> } } //~ ERROR
fn main() {}
