// E0624: a private method of a type that cannot be named
mod a {
    mod b { pub struct P; impl P { fn f(&self) {} pub fn g(&self) { self.f() } } }
    pub fn make() -> b::P { b::P }
}
fn main() {
    a::make().g();
    a::make().f(); //~
}
