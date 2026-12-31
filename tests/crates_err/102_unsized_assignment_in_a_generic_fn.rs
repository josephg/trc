// E0277: a value without a size is assigned in a generic fn, whose library writes no instructions for it
//@ env
DERUST_STRICT=
//@ a.rs
pub trait ToBar { fn to_bar(&self) -> u32; }
pub struct Fat<T: ?Sized> { pub a: u32, pub ptr: T }
pub fn bad<T>(f5: &mut Fat<dyn ToBar>, z: Box<dyn ToBar>, _t: T) { f5.ptr = *z; } //~
//@ main.rs: a
impl a::ToBar for X { fn to_bar(&self) -> u32 { self.0 } } struct X(u32);
fn main() { let mut f = a::Fat { a: 1, ptr: X(2) }; a::bad(&mut f, Box::new(X(3)), 1u8); }
