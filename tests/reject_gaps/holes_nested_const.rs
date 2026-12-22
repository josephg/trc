// rustc: error[E0121]: the placeholder `_` is not allowed within types on item signatures for constants
fn main() { const C: (_, u8) = (1u8, 2); }
