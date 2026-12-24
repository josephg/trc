// Constants of a generic type with a derived `==` in patterns; `==` by hand for other arguments does not matter.
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
enum T<A> { X(A), Y }
struct No;
impl PartialEq for T<No> { fn eq(&self, _: &Self) -> bool { false } }
const X: T<u8> = T::X(3);
const Y: T<u8> = T::Y;
fn f(t: T<u8>) -> u8 { match t { X => 1, Y => 2, T::X(n) => n } }
macro_rules! add { ($a:expr, $b:expr) => { $a + $b }; }
macro_rules! lit { ($a:expr, $v:expr) => { match $v { $a => true, _ => false } }; }
fn main() { println!("{} {} {} {} {}", f(X), f(Y), f(T::X(9)), add!(1, 2), lit!(-4, 0 - 4)); }
