// E0107
struct S(u8); fn main() { let S::<'static>(_) = S(1); }
