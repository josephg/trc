// E0603: a private const as a pattern
mod a { const C: i32 = 1; pub fn g() -> i32 { C } }
fn main() {
    match a::g() {
        a::C => {} //~
        _ => {}
    }
}
