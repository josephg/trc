// E0616: the name of a private field as an argument
mod a {
    pub struct S { x: i32, pub y: i32 }
    pub struct T(i32, pub i32);
    pub struct G<X> { v: X, pub w: X }
    pub fn s() -> S { S { x: 1, y: 2 } }
    pub fn t() -> T { T(1, 2) }
    pub fn g() -> G<i32> { G { v: 1, w: 2 } }
    impl S { fn m(&self) -> i32 { self.x } fn new() -> S { s() } const K: i32 = 1; pub fn all() -> i32 { S::new().m() + S::K } }
    impl T { pub fn all(&self) -> i32 { let T(a, b) = self; *a + *b } }
    impl<X: Copy> G<X> { fn m(&self) -> X { self.v } pub fn n(&self) -> X { self.m() } }
}
macro_rules! get { ($s:expr, $f:ident) => { $s.$f } } //~
fn main() {
    let s = a::s();
    let _y = get!(s, y);
    let _y = get!(s, x); //~
}
