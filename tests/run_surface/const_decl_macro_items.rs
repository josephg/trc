// edition: 2024
// By the new core: decl_macro_items.
#![feature(decl_macro)]
macro both($a:ident, $e:expr) { struct S(u32); impl S { fn get(&self) -> u32 { self.0 + K } } const K: u32 = 10; fn $a() -> u32 { S($e).get() } }
fn main() { both!(x, 3); println!("{}", x()); }
