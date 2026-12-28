use lab::*; macro_rules! push_all { ($v:ident;) => {}; ($v:ident; $e:expr $(, $r:expr)*) => { $v.push($e); push_all!($v; $($r),*); } }
fn main() { let mut v = Vec::new(); push_all!(v; 1, 2 + 3, { let k = 4; k * 2 }); show!(v); }
