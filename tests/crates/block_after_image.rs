// A `const fn` with `const { .. }` in it runs for a type in a signature, before the crate is saved, and again for a body.
//@ range.rs
#[derive(Clone, Copy)]
pub struct Ranged<const LOW: i32, const HIGH: i32>(i32);
impl<const LOW: i32, const HIGH: i32> Ranged<LOW, HIGH> {
    pub const MIN: Self = Self::of::<LOW>();
    pub const fn of<const VALUE: i32>() -> Self {
        const {
            assert!(LOW <= VALUE && VALUE <= HIGH);
        }
        Ranged(VALUE)
    }
    pub const fn get(self) -> i32 {
        self.0
    }
}
//@ user.rs: range
use range::Ranged;
pub struct Table(pub [u8; Ranged::<4, 9>::MIN.get() as usize]);
pub fn low() -> (i32, i32) {
    (Ranged::<4, 9>::MIN.get(), Ranged::<-3, 9>::MIN.get())
}
//@ main.rs: user
fn main() {
    println!("{:?} {}", user::low(), user::Table([1; 4]).0.len());
}
//@ expected
(4, -3) 4
