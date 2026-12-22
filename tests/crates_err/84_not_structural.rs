// rustc: must be annotated with derive(PartialEq)
//@ a.rs
pub struct S(pub u8);
impl PartialEq for S { fn eq(&self, _: &S) -> bool { true } }
pub const X: S = S(1);
//@ main.rs: a
fn main() {
    match a::S(2) {
        a::X => {} //~
        _ => {}
    }
}
