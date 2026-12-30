// edition: 2024
// Raw pointers that lose the size of what they lead to.
use std::fmt::Debug;
#[derive(Debug, Clone, Copy)] enum E { A, B }
fn main() {
    let a: &dyn Debug = &E::B; println!("{:?}", a);
    let r = &E::A; let c: *const dyn Debug = r; println!("{:?}", unsafe { &*c });
    let b: *const dyn Debug = &5u8; println!("{:?}", unsafe { &*b });
    let d: *const dyn Debug = &E::B; println!("{:?}", unsafe { &*d });
    let s: *const [u8] = &[1u8, 2]; println!("{:?}", unsafe { &*s });
}
