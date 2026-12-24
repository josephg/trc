//@ a.rs:
#[non_exhaustive] pub enum E { A, B }
#[non_exhaustive] #[derive(Default)] pub struct S { pub x: i32 }
#[non_exhaustive] #[derive(Default)] pub struct T(pub i32);
pub enum V { #[non_exhaustive] P { x: i32 }, #[non_exhaustive] Q(i32), R }
impl E { pub fn new() -> E { E::A } }
impl V { pub fn new() -> V { V::Q(1) } }
//@ main.rs: a
use a::{E, S, T, V};
fn main() {
    let S { x, .. } = S::default();
    let T { 0: y, .. } = T::default();
    let e = match E::new() { E::A => 1, E::B => 2, _ => 3 };
    let v = match V::new() { V::P { x, .. } => x, V::R => 5, _ => 6 };
    println!("{x} {y} {e} {v}");
}
//@ expected
0 0 1 6
