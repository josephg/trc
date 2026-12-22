// E0603: a private static
mod a { static C: i32 = 1; pub fn g() -> i32 { C } }
fn main() {
    a::g();
    let _c = a::C; //~
}
