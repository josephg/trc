// E0597
struct Mm<'a, T>(&'a mut T); impl<'a, T> Mm<'a, T> { fn rb(&mut self) -> Mm<'_, T> { Mm(self.0) } fn mk(x: &'a mut T) -> Self { Mm(x) } } fn f1<T>(a: Mm<'_, T>, b: Mm<'_, T>, l: bool) -> Result<u8, u8> { Ok(1) } fn f2<T>(a: Mm<'_, T>, b: Mm<'_, T>, l: bool) -> Result<u8, u8> { Ok(1) } fn id1<'a>(x: &'a u8) -> &'a u8 { x } fn id2<'a>(x: &'a u8) -> &'a u8 { x }
fn e() { let f = if true { id1 } else { id2 }; let r; { let a = 1; r = f(&a); } drop(r); } //~ ERROR
fn main() {}
