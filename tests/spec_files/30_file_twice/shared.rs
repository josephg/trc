pub struct S;
static mut N: i64 = 0;
pub fn inc() -> i64 { unsafe { N += 1; N } }
