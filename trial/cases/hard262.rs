use lab::*; trait B { fn b(&self) -> u8 { 1 } } trait C: B { fn c(&self) -> u8 { self.b() + 10 } }
struct X; struct Y(u8); impl B for X {} impl C for X {} impl B for Y { fn b(&self) -> u8 { self.0 } } impl C for Y {}
fn g<T: C>(t: &T) -> u8 { t.b() + t.c() }
fn main() { let v: Vec<Box<dyn C>> = vec![Box::new(X), Box::new(Y(4))]; for c in &v { show!(c.c(), c.b()) } show!(g(&X), g(&Y(2))); }
