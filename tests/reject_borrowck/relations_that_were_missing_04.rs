// lifetime
pub fn foo<'a>(x: &'a u32) -> &'a u32 where 'a: 'a { panic!() } pub fn fo2<'a>(x: &'a u32) -> &'a u32 { x } pub trait Tr { fn foo(&self) {} } pub struct Mw<T: ?Sized>(T); pub trait Fo<'a>: Br<'a> {} pub trait Br<'a> {} pub trait Get { fn get() -> Self; } pub fn ig<G: Get>() {} pub trait Ha { type Ty; } impl Ha for &'static () { type Ty = (); } pub fn st<T>() where for<'a> T: 'a {} pub trait Pj { type X: ?Sized; }
fn bar<'a>(input: &'a u32, f: fn(&'a u32) -> &'a u32) -> &'static u32 { let g = f as unsafe fn(_) -> _; unsafe { g(input) } } //~ ERROR
fn main() {}
