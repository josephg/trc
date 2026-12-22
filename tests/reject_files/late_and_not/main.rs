macro_rules! file { ($(#[$a:meta])* $n:ident) => { $(#[$a])* mod $n; } }
file! { z }
mod a;
fn main() {}
