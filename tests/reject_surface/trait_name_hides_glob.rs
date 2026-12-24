mod a { pub trait T { fn f(&self) {} } impl T for () {} }
fn main() {
    use a::*;
    struct T;
    let _ = T;
    ().f(); //~ ERROR no method
}
