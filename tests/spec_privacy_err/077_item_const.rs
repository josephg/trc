// E0603: a private const
mod a { const C: i32 = 1; pub fn g() -> i32 { C } }
fn main() {
    a::g();
    let _c = a::C; //~
}
