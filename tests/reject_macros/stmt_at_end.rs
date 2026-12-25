macro_rules! m { ($s:stmt) => { $s } }
macro_rules! through { ($($t:tt)*) => { m!($($t)*) } }
fn f() -> i32 { through!(32) }
fn main() { f(); }
