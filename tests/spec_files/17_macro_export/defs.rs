pub fn helper() -> i64 { 7 }
#[macro_export] macro_rules! exported { ($e:expr) => { $e + $crate::defs::helper() } }
macro_rules! local { () => { 3 } }
pub(crate) use local;
