mod k;
mod m;
mod i { pub mod k; }
pub fn n() -> i64 { k::n() * 100 + m::n() * 10 + i::k::n() }
