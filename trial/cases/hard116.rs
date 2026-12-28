use lab::*; enum No {}
fn f(r: Result<u8, No>) -> u8 { match r { Ok(x) => x, Err(e) => match e {} } }
fn main() { show!(f(Ok(4))); }
