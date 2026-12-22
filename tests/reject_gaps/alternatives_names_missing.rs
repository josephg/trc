// rustc: error[E0408]: variable `y` is not bound in all patterns
fn main() { match ((1i64, 2i64), 3u8) { ((x, _) | (_, y), _) if true => {} _ => {} } }
