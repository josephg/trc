extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
type A<T: Tr> = T::X; trait Tr { type X; } impl Tr for u8 { type X = u16; } type B<T> = <T as Tr>::X; fn f(x: A<u8>) -> B<u8> { x } fn h<T: Tr>(x: T::X) -> A<T> { let y: A<T> = x; y } fn main() { p(f(1000) as isize); p(h::<u8>(2000) as isize); }
