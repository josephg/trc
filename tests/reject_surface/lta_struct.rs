// E0107
struct S<'a>(&'a u8); fn main() { let _ = S::<'static, 'static>(&1); }
