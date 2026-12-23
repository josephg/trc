// Fn pointers with different ABIs are different types, also where the ABIs are called in the same way.
trait Z { fn n() -> u32; } impl Z for extern "C" fn(u8) -> u8 { fn n() -> u32 { 1 } } impl Z for extern "system" fn(u8) -> u8 { fn n() -> u32 { 2 } } impl<A> Z for fn(A) { fn n() -> u32 { 3 } }
extern "system" fn f(x: u8) -> u8 { x + 1 } extern "C" fn g(x: u8) -> u8 { x + 2 }
fn n<T: Z>(_: T) -> u32 { T::n() }
fn main() { println!("{} {}", n(f as extern "system" fn(u8) -> u8), n(g as extern "C" fn(u8) -> u8)); let h: extern "system" fn(u8) -> u8 = f; println!("{} {}", h(1), std::any::type_name::<extern "system" fn(u8) -> u8>()); }
