#[derive(Clone, Copy)]
enum E {}
union U { a: (u8, E), b: () }
const X: () = { let _x = unsafe { U { b: () }.a }; };
fn main() {}
