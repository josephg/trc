macro_rules! m { ($s:stmt) => { $s } }
fn main() { let _x: i32 = m!(42); }
