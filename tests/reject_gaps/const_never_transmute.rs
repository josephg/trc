enum E {}
const X: () = { let _x: E = unsafe { std::mem::transmute(()) }; };
fn main() {}
