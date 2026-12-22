// E0004: an enum of another crate
//@ a.rs
pub enum E { A, B(bool) }
pub fn f() -> E { E::A }
//@ main.rs: a
fn main() {
    match a::f() { //~
        a::E::A | a::E::B(true) => {}
    }
}
