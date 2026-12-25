trait Tr { fn f<'a>(x: &'a u8) -> &'a u8; }
struct A;
impl Tr for A {
    fn f<'a: 'a>(x: &'a u8) -> &'a u8 { x } //~ ERROR lifetime parameters or bounds on method `f` do not match the trait declaration
}
fn main() { A::f(&1); }
