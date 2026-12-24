#![deny(improper_ctypes_definitions)]
struct A(String);
impl A {
    extern "C" fn f(self, n: i32) -> i32 { n } //~ ERROR
}
fn main() { println!("{}", A(String::new()).f(1)); }
