use std::mem::offset_of;
trait C { type D<T>; }
trait E { type F: C<D = u8>; } //~ ERROR E0107
struct S { a: u8, c: [u8] }
struct T { x: u8, y: S }
fn main() {
    offset_of!(S, a);
    offset_of!(S, c); //~ ERROR E0277
    offset_of!(T, y); //~ ERROR E0277
    offset_of!((u8, [u8]), 1); //~ ERROR E0277
}
