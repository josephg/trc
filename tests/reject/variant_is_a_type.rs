// An imported variant is also a type, so there is no other one of its name.
struct S { x: u8 }
enum E { S }
use E::S;
fn main() { let _ = E::S; }
