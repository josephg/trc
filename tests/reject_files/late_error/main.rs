macro_rules! file { ($(#[$a:meta])* $n:ident) => { $(#[$a])* mod $n; } }
file! { a }
file! { b }
fn main() {}
