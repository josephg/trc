pub const K: i64 = 4;
pub fn f(d: i64) -> i64 { if d > 50 { K } else { super::m61::f(d + 1) + K } }
