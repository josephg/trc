#![feature(negative_impls)]
trait Bad {} impl<T: Bad + ?Sized> Bad for &T {} trait To {} impl !Bad for str {}
impl<T: Bad + Copy> To for Vec<T> {} impl To for Vec<u8> {} impl Bad for u8 {}
fn main() {}
