// -: a public field of a private type
mod a {
    struct P;
    pub struct S { pub p: P }
    pub fn s() -> S { S { p: P } }
}
fn main() {
    let s = a::s();
    let _p = s.p; //~
}
