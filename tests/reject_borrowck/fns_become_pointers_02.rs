// E0597
struct Mm<'a, T>(&'a mut T); impl<'a, T> Mm<'a, T> { fn rb(&mut self) -> Mm<'_, T> { Mm(self.0) } fn mk(x: &'a mut T) -> Self { Mm(x) } } fn f1<T>(a: Mm<'_, T>, b: Mm<'_, T>, l: bool) -> Result<u8, u8> { Ok(1) } fn f2<T>(a: Mm<'_, T>, b: Mm<'_, T>, l: bool) -> Result<u8, u8> { Ok(1) } fn id1<'a>(x: &'a u8) -> &'a u8 { x } fn id2<'a>(x: &'a u8) -> &'a u8 { x }
fn j() { fn x<'a, T>(a: &'a T, b: &T) -> &'a T { a } fn y<'a, T>(a: &'a T, b: &T) -> &'a T { a } for f in [x::<u8>, y::<u8>] { let a = 1; let r = { let b = 2; f(&b, &a) }; drop(r); } } //~ ERROR
fn main() {}
