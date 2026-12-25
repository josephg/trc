// Private types in values that a module gives away are no error as long as nothing here has one of its own.
trait D { fn f(&self) -> u8; }
mod m {
    struct P;
    pub struct W(P);
    impl crate::D for Vec<W> { fn f(&self) -> u8 { self.len() as u8 } }
    impl crate::D for Option<P> { fn f(&self) -> u8 { let x: [P; 0] = []; x.f() + 1 } }
    impl crate::D for [P; 0] { fn f(&self) -> u8 { 1 } }
    pub fn g() -> Vec<W> { vec![W(P)] }
    pub fn h() -> impl crate::D { None::<P> }
    pub fn i() -> Box<dyn crate::D> { Box::new([P; 0]) }
}
fn main() {
    println!("{} {} {}", m::g().f(), m::h().f(), m::i().f());
    fn in_fn() { #[derive(Clone, Debug)] struct Q; let l = vec![Q; 2]; println!("{:?}", l.clone().into_iter().map(|q| Some(q)).collect::<Vec<_>>()); }
    in_fn();
}
