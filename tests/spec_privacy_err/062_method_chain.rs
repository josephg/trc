// E0624: a private method in a chain
mod a { pub struct S; impl S { pub fn a(self) -> S { self } fn b(self) -> S { self } pub fn c(self) -> S { self.b() } } }
fn main() {
    a::S.a().c().a();
    a::S.a().b().a(); //~
}
