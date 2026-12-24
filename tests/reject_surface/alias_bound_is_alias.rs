type G = u8;
type F<T: G> = Box<T>; //~ ERROR
fn main() {}
