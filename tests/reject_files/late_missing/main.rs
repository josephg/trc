macro_rules! file { ($(#[$a:meta])* $n:ident) => { $(#[$a])* mod $n; } }
mod a;
file! { b }
fn main() {}
