trait H: Sized { fn h<T: AsRef<[u8]>>(t: T) -> Result<Self, u32>; }
macro_rules! m { ($($n:expr)+) => { $(impl H for [u8; $n] { fn h<T: AsRef<[u8]>>(t: T) -> Result<Self, u32> { let mut o = [0u8; $n]; let r = t.as_ref(); if r.len() != $n { return Err(r.len() as u32); } o.copy_from_slice(r); Ok(o) } })+ } }
m! { 1 2 65536 1073741824 2147483648 3221225472 }
fn main() { println!("{:?} {:?}", <[u8; 2]>::h("ab"), <[u8; 1]>::h("ab")); }
