// E0603: a private unit struct as a value
mod a { struct S; pub fn g() { let _s = S; } }
fn main() {
    a::g();
    let _s = a::S; //~
}
