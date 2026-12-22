// -: a private type through a public alias
mod a {
    struct P;
    pub type A = P;
    pub fn f() { let _p = P; }
}
fn main() {
    a::f();
    let _p: a::A; //~
}
