mod m { fn f() {} #[macro_export] macro_rules! call { () => { $crate::m::f() } } }
fn main() { call!(); }
