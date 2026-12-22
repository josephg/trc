// E0603: a private struct in a literal
mod a { struct S { pub x: i32 } pub fn g() { let _s = S { x: 1 }; } }
fn main() {
    a::g();
    a::S { x: 1 }; //~
}
