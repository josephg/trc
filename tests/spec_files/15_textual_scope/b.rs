macro_rules! w { () => { v!() * 10 } }
pub fn n() -> i64 { w!() }
macro_rules! v { () => { 300 } }
