macro_rules! file { ($(#[$a:meta])* $n:ident) => { $(#[$a])* mod $n; } }
file! { a }
mod a {}
fn main() {}
