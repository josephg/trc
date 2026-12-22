macro_rules! load { ($n:ident) => { pub mod $n; } }
macro_rules! num { ($e:expr) => { pub fn n() -> i64 { $e } } }
