mod a { pub mod b { pub(in super) fn f() -> u32 { 1 } pub(in super::super) fn g() -> u32 { 1 } pub(in self) fn h() -> u32 { f() } pub fn i() -> u32 { h() } } pub fn g() -> u32 { b::f() } }
fn main() { a::g(); a::b::g(); a::b::i(); }
