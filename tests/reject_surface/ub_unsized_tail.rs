// E0080: in the slice that a struct ends in
struct F<T: ?Sized> { a: u8, t: T }
const X: &F<[bool]> = unsafe { std::mem::transmute::<&F<[u8]>, _>(&F { a: 1, t: [0u8, 1, 2] }) };
fn main() { let _ = X.a; }
