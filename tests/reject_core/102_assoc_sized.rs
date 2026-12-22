// E0277
trait D { type T; }
impl D for u8 { type T = str; }
fn main() {}
