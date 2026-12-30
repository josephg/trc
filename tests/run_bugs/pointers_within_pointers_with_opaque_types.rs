trait T { type O<'a>; } struct S; impl T for S { type O<'a> = &'a u8; } fn mk() -> impl Fn(&u8) -> u8 { |x| *x }
fn go<O, F: for<'a> Fn(&'a O, fn(Box<dyn for<'b> Fn(<S as T>::O<'b>) -> O + 'a>) -> u8) -> u8>(o: O, f: F) -> u8 { f(&o, |_| 4) }
fn main() { println!("{}", go(mk(), |o, g| o(&1) + g(Box::new(|_| panic!())))); }
