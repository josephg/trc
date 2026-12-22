


macro_rules! there { () => { crate::p(line!() as i64) } }
macro_rules! wrap { ($e:expr) => { crate::p($e as i64) } }
