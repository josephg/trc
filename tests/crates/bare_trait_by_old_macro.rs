// A path that a macro of an old edition was given is of that edition where it is a type (static_assertions).
//@ old.rs:; --edition 2018
#[macro_export] macro_rules! object_safe { ($($x:path),+) => { $(const _: Option<&$x> = None;)+ }; }
#[macro_export] macro_rules! boxed { ($x:path, $e:expr) => { { let b: Box<$x> = Box::new($e); b } }; }
//@ main.rs: old; --edition 2024
trait Speak { fn speak(&self) -> u8; }
impl Speak for u8 { fn speak(&self) -> u8 { *self + 1 } }
old::object_safe!(Speak, std::fmt::Debug);
fn main() { println!("{} {:?}", old::boxed!(crate::Speak, 6u8).speak(), old::boxed!(std::fmt::Debug, 7)); }
//@ expected
7 7
