use lab::*; macro_rules! try_all { ($($e:expr),*) => { (|| { let mut n = 0; $( n += $e?; )* Some(n) })() } }
fn main() { let a = Some(1); let b: Option<i32> = None; show!(try_all!(a, Some(2)), try_all!(a, b)); }
