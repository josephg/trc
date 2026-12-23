// The rest of a struct is taken out of a box, also in a closure.
#[derive(Debug)] struct D(i32); impl Drop for D { fn drop(&mut self) { println!("d{}", self.0); } } struct P { a: D, b: D }
fn f1(v: Box<P>) -> P { P { a: D(9), ..*v } }
fn f2(v: Box<P>) -> P { P { a: D(9), ..(*v) } }
fn f3(v: Box<P>) -> P { let f = || P { a: D(9), ..*v }; f() }
fn f4(v: Box<P>) -> P { let f = || P { a: D(9), ..(*v) }; f() }
fn f5(v: Box<Box<P>>) -> P { let f = || { let w = 5; println!("{w}"); P { a: D(9), ..(**v) } }; f() }
fn f6(v: Box<(P, P)>) -> P { let f = move || P { b: D(9), ..v.1 }; f() }
fn m() -> Box<P> { Box::new(P { a: D(1), b: D(2) }) }
fn main() { println!("{:?}", f1(m()).b); println!("{:?}", f2(m()).b); println!("{:?}", f3(m()).b); println!("{:?}", f4(m()).b); println!("{:?}", f5(Box::new(m())).b); println!("{:?}", f6(Box::new((*m(), *m()))).a); }
