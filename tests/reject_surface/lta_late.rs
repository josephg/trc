// E0794
fn f<'a>(x: &'a u8) {} fn main() { f::<'static>(&1); }
