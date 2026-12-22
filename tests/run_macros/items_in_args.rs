// Macros that make items, called in the arguments of others and by path.
#![feature(decl_macro)]
mod deep { pub fn f() -> i32 { 3 } macro_rules! own { () => {{ fn only_here() -> i32 { 13 } only_here() }} } pub(crate) use own; }
macro_rules! i { () => {{ use deep::f; f() }} }
macro j() {{ use deep::f; f() }}
macro_rules! k { () => {{ fn f() -> i32 { 4 } f() }} }
macro_rules! id { ($($t:tt)*) => { $($t)* } }
fn main() { assert!(j!() == 3 && deep::own!() == 13); assert!(i!() == 3 && k!() == 4); assert_eq!(id!(id!(k!()) + 1), 5); }
