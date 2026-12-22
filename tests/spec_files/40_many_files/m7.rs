pub const K: i64 = 18;
pub fn f(d: i64) -> i64 { if d > 50 { K } else { super::m50::f(d + 1) + K } }
