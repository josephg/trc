// E0277: a value without a size is assigned in a fn without parameters, for which a library writes instructions only if it may lack something
//@ env
DERUST_STRICT=
//@ a.rs
pub trait ToBar { fn to_bar(&self) -> u32; }
pub struct Fat<T: ?Sized> { pub a: u32, pub ptr: T }
pub fn worse(f5: &mut Fat<dyn ToBar>, z: Box<dyn ToBar>) { f5.ptr = *z; } //~
//@ main.rs: a
impl a::ToBar for X { fn to_bar(&self) -> u32 { self.0 } } struct X(u32);
fn main() { let mut f = a::Fat { a: 1, ptr: X(2) }; a::worse(&mut f, Box::new(X(3))); }
