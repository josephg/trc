// Files with the same text: what is at the same place in each must be kept apart. One file is two modules.
extern "C" { fn putchar(c: i32) -> i32; }
pub fn p(n: i32) { if n > 9 { p(n / 10); } unsafe { putchar(48 + n % 10); } }
#[macro_use] mod m;
mod a; mod b; #[path = "a.rs"] mod c;
fn main() { a::add(1); b::add(2); c::add(3); p(a::get()); p(b::get()); p(c::get()); p(a::name().as_bytes().len() as i32); p(b::name().as_bytes().len() as i32); }
