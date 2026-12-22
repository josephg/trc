// E0107
enum E<'a, 'b> { V(&'a u8, &'b u8) } fn main() { let _ = E::V::<'static>(&1, &2); }
