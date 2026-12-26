// E0515
fn j(x: u8) -> &'static dyn Fn() -> u8 { &move || x } //~ ERROR
fn main() {}
