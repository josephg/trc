// E0107
fn f<'a>() -> &'a u8 { &1 } fn main() { f::<'static, 'static>(); }
