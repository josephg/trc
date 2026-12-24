// E0423: the constructor of such a tuple struct is private
//@ a.rs:
#[non_exhaustive] pub enum E { A, B }
#[non_exhaustive] #[derive(Default)] pub struct S { pub x: i32 }
#[non_exhaustive] #[derive(Default)] pub struct T(pub i32);
pub enum V { #[non_exhaustive] P { x: i32 }, #[non_exhaustive] Q(i32), R }
impl E { pub fn new() -> E { E::A } }
impl V { pub fn new() -> V { V::Q(1) } }
//@ main.rs: a
use a::T;
fn main() {
    let _t = T(1); //~
}
