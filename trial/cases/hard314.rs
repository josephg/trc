use lab::*; fn f(a: Option<Option<u8>>, b: Result<u8, ()>) -> Option<u8> { let g = |r: Result<u8, ()>| -> Result<u8, ()> { Ok(r? + 1) }; Some(a?? + g(b).ok()?) }
fn main() { show!(f(Some(Some(1)), Ok(2)), f(Some(None), Ok(2)), f(None, Ok(1)), f(Some(Some(1)), Err(()))); }
