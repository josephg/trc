// E0603: a variant of a private enum
mod a { enum E { A } pub fn g() { let _e = E::A; } }
fn main() {
    a::g();
    let _e = a::E::A; //~
}
