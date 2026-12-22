// E0603: a private alias
mod a { type T = i32; pub fn g() -> T { 1 } }
fn main() {
    let _x: a::T = a::g(); //~
}
