use lab::*; fn mk<T: Default>() -> T { T::default() }
fn main() { let a: u8 = mk(); let b = mk::<bool>(); let mut c = mk(); c = 7i64; show!(a, b, c); }
