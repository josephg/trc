// E0794
fn f(x: &u8) {} fn main() { f::<'static>(&1); }
