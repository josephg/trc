// A compilation that begins again, here for `to_vec`, starts without the opaque types of the first.
trait Tr { fn n(&self) -> i32; } impl Tr for i32 { fn n(&self) -> i32 { *self } }
struct C(u8); impl Tr for C { fn n(&self) -> i32 { self.0 as i32 } }
fn send<T: Send>(t: T) -> T { t }
fn main() { let a = send(plain()); assert!(a.n() == 3 && cell().n() == 4 && [1, 2].to_vec().len() == 2); }
fn plain() -> impl Tr { 3 }
fn cell() -> impl Tr { C(4) }
