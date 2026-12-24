// Modules in files that are declared in bodies of fns: the path is relative to where the file of the module around is.
mod a {
    pub struct P { x: u8 }
    impl P {
        pub fn f() -> i32 {
            {
                pub mod q { #[path = "deep.rs"] pub mod deep; pub(super) fn g() -> i32 { deep::X } }
                fn h() -> i32 { q::g() + 1 }
                #[path = "../x.rs"] mod lazy;
                struct In { a: i32 }
                pub(super) fn k() -> In { In { a: lazy::X } }
                { #[path = "../sub/y.rs"] mod l2; struct Z(i32); let P { x } = P { x: 1 }; h() + k().a + Z(l2::y()).0 + x as i32 }
            }
        }
        // Bodies behind one with a file: these have items too.
        pub fn g(&self) -> u8 { struct K; impl K { fn a() -> u8 { 4 } } K::a() + self.x }
    }
    pub fn mk() -> P { fn i() -> P { P { x: 2 } } i() }
    pub(super) fn e() -> i32 { P::f() }
}
fn first() -> i32 { fn before() -> i32 { 1 } #[path = "x.rs"] mod x; fn after() -> i32 { x::X } before() + after() }
macro_rules! m { ($p:literal) => { fn made() -> i32 { #[path = $p] mod x; x::X } } }
m!("x.rs");
fn z() -> u8 { fn y() -> u8 { 1 } y() }
fn main() { println!("{} {} {} {} {}", a::e(), a::mk().g(), first(), made(), z()); }
