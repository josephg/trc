// Default parameters of type aliases.
use std::ops::*; #[derive(Debug, PartialEq)] pub struct Er; pub type Res<T = u8, E = Er> = Result<T, E>; pub type Arr<T, const N: usize = 3> = [T; N];
fn f(x: Res) -> Res<i32> { if x? == 1 { Err(Er) } else { Ok(5) } }
fn main() { println!("{:?} {:?} {:?}", f(Ok(1)), f(Ok(2)), Res::<i32>::Ok(3)); let a: Arr<u8> = [1; 3]; println!("{a:?}"); }
