// Files that macros name, which name others, by macros and without, and define macros, names and closures of their own.
extern "C" { fn putchar(c: i32) -> i32; }
pub fn p(n: i32) { if n > 9 { p(n / 10); } unsafe { putchar(48 + n % 10); } }
macro_rules! file { ($(#[$a:meta])* $n:ident) => { $(#[$a])* mod $n; }; (pub $n:ident) => { pub mod $n; } }
macro_rules! inside { ($n:ident { $($t:tt)* }) => { pub mod $n { $($t)* } } }
file! { a }
inside! { i { file! { pub b } pub mod c; pub fn f() -> i32 { b::f() + c::f() } } }
file! { #[path = "odd/d.rs"] d }
file! { #[macro_use] m }
file! { gone }
mod gone { pub fn f() -> i32 { 8 } }
made! { made_by_m }
fn main() { p(a::f()); p(i::f()); p(d::f()); p(m!()); p(made_by_m()); p(gone::f()); p(a::k::deep()); }
