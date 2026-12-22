pub const K: i64 = 1;
pub fn f(d: i64) -> i64 { if d > 50 { K } else { super::m105::f(d + 1) + K } }
