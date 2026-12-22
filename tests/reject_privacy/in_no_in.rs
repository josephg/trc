mod a { pub mod b { pub(crate::a) fn f() {} } }
fn main() {}
