// E0597
struct Q<'a>(&'a u8); fn tk<'x, F: Fn(&'x u8) -> u8>(f: F, x: &'x u8) -> u8 { f(x) } fn tr<'x, F: Fn(&'x u8) -> &'x u8>(f: F, x: &'x u8) -> &'x u8 { f(x) }
fn j() -> u8 { let c = |x: &'static u8| 1; let z = 1; tk(c, &z) } //~ ERROR
fn main() {}
